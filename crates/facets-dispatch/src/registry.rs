use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::{CommandHandler, CommandRequirements, DispatchCommandTransport};

pub struct CommandEntry {
    pub name: &'static str,
    pub transports: Vec<DispatchCommandTransport>,
    pub requirements: CommandRequirements,
    pub handler: Arc<dyn CommandHandler>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    DuplicateCommand(&'static str),
    EmptyCommandName,
}

pub struct DispatchCommandRegistry {
    entries: HashMap<&'static str, CommandEntry>,
}

impl DispatchCommandRegistry {
    pub fn new(entries: Vec<CommandEntry>) -> Result<Self, RegistryError> {
        let mut names = HashSet::new();
        let mut indexed = HashMap::new();
        for entry in entries {
            if entry.name.trim().is_empty() {
                return Err(RegistryError::EmptyCommandName);
            }
            if !names.insert(entry.name) {
                return Err(RegistryError::DuplicateCommand(entry.name));
            }
            indexed.insert(entry.name, entry);
        }
        Ok(Self { entries: indexed })
    }

    pub fn get(&self, name: &str) -> Option<&CommandEntry> {
        self.entries.get(name)
    }

    pub fn command_names(&self) -> Vec<&'static str> {
        let mut names = self.entries.keys().copied().collect::<Vec<_>>();
        names.sort_unstable();
        names
    }
}
