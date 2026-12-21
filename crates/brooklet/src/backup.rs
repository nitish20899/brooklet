//! Your data as one file, putting such a file back, and erasing everything.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::app::{App, BACKED_UP, Core, REPO};
use crate::error::{Fail, Res};
use crate::{js, plaid};

impl Core {
    /// Everything except the keys in secrets.json, as one file. It does hold the tokens of bank connections,
    /// which is what lets a restore keep them working, so it should be kept as private as the app's own folder.
    pub fn backup(&self) -> Res<Value> {
        let mut files = Map::new();
        for name in BACKED_UP {
            if let Some(v) = self.store.read(name)? {
                files.insert(name.to_string(), v);
            }
        }
        Ok(
            json!({ "app": REPO, "version": crate::VERSION, "exported": js::now_iso(), "files": files }),
        )
    }

    pub fn restore(&mut self, body: &Value) -> Res<Value> {
        let files = js::get(body, "backup")
            .filter(|b| js::truthy(b))
            .and_then(|b| js::get(b, "files"))
            .and_then(Value::as_object);
        let Some(files) = files else {
            return Err(Fail::new(400, "That is not a backup made by this app."));
        };
        let names: Vec<&str> = files
            .keys()
            .map(String::as_str)
            .filter(|n| BACKED_UP.contains(n))
            .collect();
        let transactions = match files.get("transactions.json") {
            Some(Value::Object(all)) if !names.is_empty() => all.len(),
            Some(Value::Array(all)) if !names.is_empty() => all.len(),
            _ => return Err(Fail::new(400, "That backup holds no transactions.")),
        };
        if files
            .get("items.json")
            .is_some_and(|items| !items.is_array())
        {
            return Err(Fail::new(400, "That backup is damaged."));
        }
        for name in BACKED_UP {
            match files.get(name) {
                Some(v) => self.store.write(name, v)?,
                None => self.store.remove(name)?,
            }
        }
        self.forget_cats();
        Ok(json!({ "restored": names.len(), "transactions": transactions }))
    }
}

pub async fn erase(app: &Arc<App>) -> Res<Value> {
    let items = app.tick(|core| core.store.list("items.json")).await?;
    for item in &items {
        if let Some(token) = js::get(item, "access_token").filter(|t| js::truthy(t)) {
            let mut request = Map::new();
            request.insert("access_token".into(), token.clone());
            let _ = plaid::plaid(app, "/item/remove", request).await; // the local copy is removed either way
        }
    }
    app.tick(|core| {
        for name in BACKED_UP.iter().chain(&["user.json"]) {
            core.store.remove(name)?;
        }
        core.store.clear_secrets()?;
        core.forget_cats();
        core.ai_forget();
        Ok(json!({ "erased": true }))
    })
    .await
}
