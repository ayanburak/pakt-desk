//! file: crates/domain/src/ids.rs
//! importable: yes
//!
//! description: Separate types for each kind of identity, so one cannot be passed for another.

use serde::{Deserialize, Serialize};
use std::fmt;

// Every identity behaves the same, only the type differs.
macro_rules! identity {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

identity!(ProjectId);
identity!(SessionId);
identity!(EntryId);
identity!(AccountId);
identity!(RulingId);
