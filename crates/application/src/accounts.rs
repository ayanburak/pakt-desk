//! file: crates/application/src/accounts.rs
//! importable: yes
//!
//! description: Keeps the accounts of the user and tells how much of each is used up.

use crate::contracts::{AccountFinder, AccountStore, Adapters};
use crate::{Failure, new_id};
use domain::{Account, AccountId, AccountOrder, Session, Tool, Usage};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::time::{Duration, Instant};

// Asking starts the tool for a moment, so an answer is good for a while.
const FRESH: Duration = Duration::from_secs(60);

/// Entry point for everything a client can do with an account.
pub struct Accounts {
    store: Arc<dyn AccountStore>,
    finder: Arc<dyn AccountFinder>,
    adapters: Adapters,
    // The tools are asked from this empty folder, so no project setting reaches them.
    folder: String,
    known: Mutex<HashMap<AccountId, (Instant, Usage)>>,
}

impl Accounts {
    pub fn new(store: Arc<dyn AccountStore>, finder: Arc<dyn AccountFinder>, adapters: Adapters, folder: String) -> Self {
        Accounts { store, finder, adapters, folder, known: Mutex::default() }
    }

    /// Lists the accounts in the order of the user.
    pub fn list(&self) -> Result<Vec<Account>, Failure> {
        Ok(self.store.accounts()?.into_iter().filter(|a| a.linked).collect())
    }

    /// Lists setups on this computer that are not added yet.
    pub fn found(&self) -> Result<Vec<(Tool, String)>, Failure> {
        let added = self.list()?;
        Ok(self.finder.find().into_iter().filter(|(tool, home)| !added.iter().any(|a| a.tool == *tool && a.home == *home)).collect())
    }

    /// Adds a setup. One that was removed before returns with its old identity.
    pub fn add(&self, tool: Tool, home: &str, name: &str) -> Result<Account, Failure> {
        if !Path::new(home).is_absolute() || !Path::new(home).is_dir() {
            return Err(Failure::safe("account_missing", "the settings folder does not exist"));
        }
        let old = self.store.accounts()?.into_iter().find(|a| a.tool == tool && a.home == home);
        let id = old.map_or_else(|| AccountId(new_id()), |a| a.id);
        let account = Account { id, tool, home: home.into(), name: named(name)?, linked: true };
        self.store.save_account(&account)?;
        Ok(account)
    }

    pub fn rename(&self, id: &AccountId, name: &str) -> Result<(), Failure> {
        self.store.save_account(&Account { name: named(name)?, ..self.get(id)? })
    }

    /// Removes only the entry in the application. The sign-in and the files of the tool stay.
    pub fn remove(&self, id: &AccountId) -> Result<(), Failure> {
        self.store.save_account(&Account { linked: false, ..self.get(id)? })
    }

    pub fn arrange(&self, order: &[AccountId]) -> Result<(), Failure> {
        self.store.arrange(order)
    }

    /// Returns an account, also a removed one.
    pub fn get(&self, id: &AccountId) -> Result<Account, Failure> {
        self.store.accounts()?.into_iter().find(|a| a.id == *id).ok_or_else(|| Failure::safe("account_unknown", "no such account"))
    }

    /// Reads the usage. A recent answer is used again unless a fresh one is wanted.
    pub async fn usage(&self, id: &AccountId, fresh: bool) -> Result<Usage, Failure> {
        let recent = self.known.lock().unwrap().get(id).filter(|(at, _)| !fresh && at.elapsed() < FRESH).map(|(_, usage)| usage.clone());
        if let Some(usage) = recent {
            return Ok(usage);
        }
        let account = self.get(id)?;
        let adapter = self.adapters.get(&account.tool).ok_or_else(|| Failure::safe("usage_unsupported", "this tool is not supported"))?;
        let usage = adapter.usage(&account.home, &self.folder).await?;
        self.known.lock().unwrap().insert(id.clone(), (Instant::now(), usage.clone()));
        Ok(usage)
    }

    /// Lists the accounts that can take over a session, the best one first.
    ///
    /// An account that cannot tell its limits is left out, nobody watches to correct a wrong guess.
    pub async fn free(self: &Arc<Self>, session: &Session, order: AccountOrder, other_tools: bool) -> Result<Vec<Account>, Failure> {
        let mut asked = Vec::new();
        for account in self.list()? {
            if session.account.as_ref() != Some(&account.id) && (other_tools || account.tool == session.tool) {
                let own = self.clone();
                asked.push(tokio::spawn(async move { own.usage(&account.id, true).await.map(|usage| (account, usage)) }));
            }
        }
        let mut free = Vec::new();
        for answer in asked {
            match answer.await {
                Ok(Ok((account, usage))) if !usage.is_full() => free.push((account, usage)),
                _ => {}
            }
        }
        if order == AccountOrder::SoonestReset {
            // An untouched window has no end yet and loses nothing by waiting.
            free.sort_by_key(|(_, usage)| usage.windows.iter().max_by_key(|w| w.minutes).and_then(|w| w.resets).unwrap_or(i64::MAX));
        }
        Ok(free.into_iter().map(|(account, _)| account).collect())
    }
}

fn named(name: &str) -> Result<String, Failure> {
    let name = name.trim();
    if name.is_empty() { Err(Failure::safe("account_unnamed", "the account needs a name")) } else { Ok(name.into()) }
}
