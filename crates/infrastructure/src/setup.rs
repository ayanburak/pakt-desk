//! file: crates/infrastructure/src/setup.rs
//! importable: yes
//!
//! LocalSetup lists what an account is configured with and changes its files. Every text that
//! leaves it has its secrets hidden.
//!
//! description: Knows where each AI tool keeps its instructions, skills, hooks and MCP servers.

// NOTE: The places come from the documentation of the tools and from the installed versions,
// Claude Code 2.1.358, Codex 0.177.4 and Antigravity 1.6.2. A listed file is configured, which is
// no proof that a model received it. Where the rule of a tool is not known the state is unknown.
//
// XXX: Plugins bring skills, hooks and servers of their own. They are not listed yet.

use crate::files::LocalFiles;
use crate::masks;
use crate::program::locate;
use application::Failure;
use application::contracts::{DiskText, Fault, ProjectFiles, Resource, ResourceKind, ResourceState, Scope, ToolSetup};
use domain::{Account, Tool};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

// Claude Code follows an import in an imported file this many times.
const HOPS: usize = 4;

/// The setups of the tools below the home folder of the user.
pub struct LocalSetup {
    pub home: PathBuf,
}

impl ToolSetup for LocalSetup {
    fn resources(&self, account: &Account, project: Option<&Path>) -> Vec<Resource> {
        let mut list = List { home: &self.home, found: Vec::new(), scope: Scope::Account };
        let folder = Path::new(&account.home);
        match account.tool {
            Tool::Claude => claude(&mut list, folder, project),
            Tool::Codex => codex(&mut list, folder, project),
            Tool::Antigravity => antigravity(&mut list, folder, project),
        }
        list.found
    }

    fn read(&self, path: &str) -> Result<Option<DiskText>, Failure> {
        let (root, name) = split(path)?;
        let Some(disk) = LocalFiles.read(root, name)? else { return Ok(None) };
        Ok(Some(DiskText { text: masks::hide(Path::new(path), &disk.text)?, version: disk.version }))
    }

    fn write(&self, path: &str, text: &str, base: Option<&str>) -> Result<String, Failure> {
        let (root, name) = split(path)?;
        let disk = LocalFiles.read(root, name)?.map(|disk| disk.text).unwrap_or_default();
        LocalFiles.write(root, name, &masks::reveal(Path::new(path), text, &disk)?, base)
    }

    fn switched(&self, tool: Tool, resource: &Resource, on: bool, text: &str) -> Result<String, Failure> {
        let name = &resource.name;
        match (tool, resource.kind) {
            (Tool::Claude, ResourceKind::Skill) => json_edit(text, |all| {
                let skills = all.as_object_mut()?.entry("skillOverrides").or_insert_with(|| json!({})).as_object_mut()?;
                if on {
                    skills.shift_remove(name)
                } else {
                    skills.insert(name.clone(), "off".into())
                };
                if skills.is_empty() {
                    all.as_object_mut()?.shift_remove("skillOverrides");
                }
                Some(())
            }),
            (Tool::Antigravity, ResourceKind::Mcp) => json_edit(text, |all| {
                let server = all.get_mut("mcpServers")?.get_mut(name)?.as_object_mut()?;
                if on {
                    server.shift_remove("disabled")
                } else {
                    server.insert("disabled".into(), true.into())
                };
                Some(())
            }),
            (Tool::Codex, ResourceKind::Mcp) => toml_edit(text, |all| {
                let server = all.get_mut("mcp_servers")?.as_table_like_mut()?.get_mut(name)?.as_table_like_mut()?;
                if on {
                    server.remove("enabled")
                } else {
                    server.insert("enabled", value(false))
                };
                Some(())
            }),
            (Tool::Codex, ResourceKind::Skill) => toml_edit(text, |all| {
                let skills = all.entry("skills").or_insert_with(|| Item::Table(implicit())).as_table_mut()?;
                let entries = skills.entry("config").or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut()?;
                let file = resource.source.as_deref();
                entries.retain(|e| {
                    let field = |key: &str| e.get(key).and_then(Item::as_str);
                    field("name") != Some(name) && !field("path").is_some_and(|p| p == resource.path || Some(p) == file)
                });
                if !on {
                    let mut entry = Table::new();
                    entry.insert("name", value(name.as_str()));
                    entry.insert("enabled", value(false));
                    entries.push(entry);
                }
                if entries.is_empty() {
                    skills.remove("config");
                    if skills.is_empty() {
                        all.remove("skills");
                    }
                }
                Some(())
            }),
            _ => Err(Failure::safe("setup_no_switch", "the tool offers no switch for this")),
        }
    }
}

fn split(path: &str) -> Result<(&Path, &str), Failure> {
    let whole = Path::new(path);
    whole.parent().zip(whole.file_name().and_then(|n| n.to_str())).ok_or_else(|| Failure::safe("path_outside", path))
}

fn implicit() -> Table {
    let mut table = Table::new();
    table.set_implicit(true);
    table
}

fn no_place() -> Failure {
    Failure::safe("setup_no_switch", "the settings file does not have the expected form")
}

// The tools write their own files with two spaces as well, so only the changed lines differ.
fn json_edit(text: &str, change: impl FnOnce(&mut Value) -> Option<()>) -> Result<String, Failure> {
    let mut all = masks::parse(Path::new("a.json"), text)?.ok_or_else(no_place)?;
    change(&mut all).ok_or_else(no_place)?;
    let end = if text.is_empty() || text.ends_with('\n') { "\n" } else { "" };
    Ok(format!("{:#}{end}", all))
}

fn toml_edit(text: &str, change: impl FnOnce(&mut DocumentMut) -> Option<()>) -> Result<String, Failure> {
    let mut all: DocumentMut = text.parse().map_err(|_| Failure::safe("setup_unreadable", "the file is not valid"))?;
    change(&mut all).ok_or_else(no_place)?;
    Ok(all.to_string())
}

// --- Listing ---

struct List<'a> {
    home: &'a Path,
    found: Vec<Resource>,
    scope: Scope,
}

// A settings file with its content, which never holds a secret.
struct Settings {
    shown: String,
    source: Option<String>,
    tree: Value,
}

impl List<'_> {
    fn add(&mut self, kind: ResourceKind, name: &str, path: &Path) -> &mut Resource {
        let source = path.canonicalize().ok().and_then(|p| p.to_str().map(Into::into));
        // A folder above can be the link, the skill below it then lives elsewhere just the same.
        let linked = source.as_deref().is_some_and(|s: &str| Path::new(s) != path);
        let fault = source.is_none().then_some(Fault::BrokenLink);
        let path = path.display().to_string();
        self.found.push(Resource {
            kind,
            name: name.into(),
            path,
            source,
            linked,
            scope: self.scope,
            state: ResourceState::On,
            detail: String::new(),
            switch: None,
            editable: true,
            fault,
        });
        self.found.last_mut().unwrap()
    }

    fn instructions(&mut self, path: &Path) -> bool {
        let there = path.symlink_metadata().is_ok();
        if there {
            self.add(ResourceKind::Instructions, &name_of(path), path);
        }
        there
    }

    // Returns the settings even when the file is missing, a switch can then create it.
    fn settings(&mut self, path: &Path, editable: bool) -> Settings {
        let shown = path.display().to_string();
        let real = path.canonicalize().ok();
        let source = real.as_ref().and_then(|p| p.to_str()).map(Into::into);
        let empty = Settings { shown: shown.clone(), source, tree: Value::Null };
        if path.symlink_metadata().is_err() {
            // The folder decides whether the file could be there.
            let there = path.parent().is_some_and(Path::is_dir);
            return Settings { source: there.then_some(shown), ..empty };
        }
        let content = real.as_deref().and_then(|p| fs::read_to_string(p).ok());
        let parsed = content.map(|text| masks::hide(path, &text).and_then(|text| masks::parse(path, &text)));
        if editable {
            let entry = self.add(ResourceKind::Settings, &name_of(path), path);
            if matches!(parsed, Some(Err(_))) {
                entry.fault = Some(Fault::Unreadable);
            }
        }
        Settings { tree: parsed.and_then(Result::ok).flatten().unwrap_or_default(), ..empty }
    }

    fn skills(&mut self, folder: &Path) -> std::ops::Range<usize> {
        let first = self.found.len();
        for place in below(folder).into_iter().filter(|p| !name_of(p).starts_with('.')) {
            let file = place.join("SKILL.md");
            // A link that leads nowhere is worth a warning, a folder with other content is not.
            if file.exists() || !place.exists() {
                let name = fs::read_to_string(&file).ok().and_then(|text| title(&text)).unwrap_or_else(|| name_of(&place));
                self.add(ResourceKind::Skill, &name, &file);
            }
        }
        first..self.found.len()
    }

    // Claude Code and Codex describe hooks in the same form.
    fn hooks(&mut self, from: &Settings, trusted: Option<&Value>) {
        for (event, groups) in from.tree["hooks"].as_object().into_iter().flatten() {
            for (at, group) in groups.as_array().into_iter().flatten().enumerate() {
                for (n, hook) in group["hooks"].as_array().into_iter().flatten().enumerate() {
                    let matcher = group["matcher"].as_str().filter(|m| !m.is_empty()).map(|m| format!(" {m}")).unwrap_or_default();
                    let detail = ["command", "url", "prompt"].iter().find_map(|key| hook[*key].as_str()).unwrap_or_default().to_owned();
                    let known = trusted.map(|state| state.get(format!("{}:{}:{at}:{n}", from.shown, snake(event))).is_some());
                    let entry = self.add(ResourceKind::Hook, &format!("{event}{matcher}"), Path::new(&from.shown));
                    entry.detail = detail;
                    entry.state = match known {
                        // Codex runs a hook only after the user has trusted it there.
                        Some(false) => ResourceState::Unknown,
                        _ if from.tree["disableAllHooks"] == true => ResourceState::Off,
                        _ => ResourceState::On,
                    };
                }
            }
        }
    }

    fn servers(&mut self, from: &Settings, servers: &Value, editable: bool, state: impl Fn(&str, &Value) -> ResourceState, switch: bool) {
        for (name, server) in servers.as_object().into_iter().flatten() {
            let word = |key: &str| server[key].as_str();
            let arguments = server["args"].as_array().into_iter().flatten().filter_map(Value::as_str);
            let detail = word("command").into_iter().chain(arguments).collect::<Vec<_>>().join(" ");
            let missing = word("command").is_some_and(|c| locate(c).is_none_or(|p| !p.is_file()));
            let state = state(name, server);
            let entry = self.add(ResourceKind::Mcp, name, Path::new(&from.shown));
            entry.detail = if detail.is_empty() { word("url").or(word("serverUrl")).unwrap_or_default().into() } else { detail };
            entry.state = state;
            entry.editable = editable;
            entry.switch = from.source.clone().filter(|_| switch);
            entry.fault = entry.fault.or(missing.then_some(Fault::ProgramMissing));
        }
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn below(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    found.sort();
    found
}

// The name in the head of a skill counts, the folder can be called differently.
fn title(text: &str) -> Option<String> {
    field(text, "name")
}

fn field(text: &str, key: &str) -> Option<String> {
    let head = text.strip_prefix("---")?.split("\n---").next()?;
    let value = head.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?.trim().trim_matches(['"', '\'']);
    (!value.is_empty()).then(|| value.into())
}

fn snake(event: &str) -> String {
    let mut word = String::new();
    for letter in event.chars() {
        if letter.is_uppercase() && !word.is_empty() {
            word.push('_');
        }
        word.extend(letter.to_lowercase());
    }
    word
}

fn filled(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|text| !text.trim().is_empty())
}

// The folders from the first one down to the project.
fn down(from: Option<&Path>, project: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = project.ancestors().take_while(|f| f.parent().is_some()).map(Into::into).collect();
    if let Some(from) = from {
        folders.retain(|f| f.starts_with(from));
    }
    folders.reverse();
    folders
}

// --- Claude Code ---

fn claude(list: &mut List, folder: &Path, project: Option<&Path>) {
    // The usual account keeps this file beside its folder, every other one inside.
    let usual = list.home.join(".claude") == folder;
    let own = if usual { list.home.join(".claude.json") } else { folder.join(".claude.json") };
    let settings = list.settings(&folder.join("settings.json"), true);
    let mut seen = HashSet::new();
    list.scope = Scope::Computer;
    memory(list, Path::new("/etc/claude-code/CLAUDE.md"), &mut seen, 0);
    list.scope = Scope::Account;
    memory(list, &folder.join("CLAUDE.md"), &mut seen, 0);
    rules(list, &folder.join("rules"));
    list.skills(&folder.join("skills"));
    // These arrive with the account and are written again by the tool.
    list.scope = Scope::BuiltIn;
    for bucket in below(&folder.join("skills/synced")).into_iter().filter(|p| !name_of(p).starts_with('.')) {
        for skill in list.skills(&bucket) {
            list.found[skill].editable = false;
        }
    }
    list.scope = Scope::Account;
    list.hooks(&settings, None);
    // The running tool writes this file all the time. A change from outside could get lost.
    let state = list.settings(&own, false);
    let here = project.map(|p| state.tree["projects"][p.display().to_string()].clone()).unwrap_or_default();
    let off = |name: &str, _: &Value| {
        let rejected = here["disabledMcpServers"].as_array().is_some_and(|all| all.iter().any(|n| n == name));
        if rejected { ResourceState::Off } else { ResourceState::On }
    };
    list.servers(&state, &state.tree["mcpServers"].clone(), false, off, false);

    let Some(project) = project else { return overrides(list, &settings, &[]) };
    list.scope = Scope::Project;
    list.servers(&state, &here["mcpServers"].clone(), false, off, false);
    let folders = down(None, project);
    let before = list.found.len();
    for place in folders.iter().filter(|f| f.join(".claude") != folder) {
        memory(list, &place.join("CLAUDE.md"), &mut seen, 0);
        let first = list.found.len();
        memory(list, &place.join(".claude/CLAUDE.md"), &mut seen, 0);
        // The home folder lies above most projects. Whether another account reads this file there
        // is not documented.
        if place == list.home {
            list.found[first..].iter_mut().for_each(|file| file.state = ResourceState::Unknown);
        }
        memory(list, &place.join("CLAUDE.local.md"), &mut seen, 0);
    }
    // The other file counts only where none of the above exists.
    if list.found.len() == before {
        folders.iter().for_each(|place| memory(list, &place.join("AGENTS.md"), &mut seen, 0));
    }
    rules(list, &project.join(".claude/rules"));
    list.skills(&project.join(".claude/skills"));
    // The file for this computer comes before the shared one, and both before the account.
    let nearer = ["settings.local.json", "settings.json"].map(|name| list.settings(&project.join(".claude").join(name), true));
    nearer.iter().for_each(|settings| list.hooks(settings, None));
    overrides(list, &settings, &nearer);
    let shared = list.settings(&project.join(".mcp.json"), true);
    // The user answers for each of these in the tool, the answer can be in several files.
    list.servers(&shared, &shared.tree["mcpServers"].clone(), true, |_, _| ResourceState::Unknown, false);
}

// The first file that names a skill decides. The switch of the account does nothing where a file of
// the project has decided.
fn overrides(list: &mut List, own: &Settings, nearer: &[Settings]) {
    for skill in list.found.iter_mut().filter(|r| r.kind == ResourceKind::Skill && r.scope != Scope::BuiltIn) {
        let named = |settings: &Settings| settings.tree["skillOverrides"][&skill.name].as_str().map(|state| state == "off");
        let near = nearer.iter().find_map(named);
        if near.or_else(|| named(own)) == Some(true) {
            skill.state = ResourceState::Off;
        }
        skill.switch = own.source.clone().filter(|_| near.is_none());
    }
}

fn rules(list: &mut List, folder: &Path) {
    for path in below(folder) {
        if path.is_dir() {
            rules(list, &path);
        } else if path.extension().is_some_and(|e| e == "md") {
            list.instructions(&path);
        }
    }
}

// Adds a file and the files it imports. Each file is loaded once.
fn memory(list: &mut List, path: &Path, seen: &mut HashSet<PathBuf>, hop: usize) {
    if !list.instructions(path) {
        return;
    }
    let Ok(real) = path.canonicalize() else { return };
    if hop > 0 {
        list.found.last_mut().unwrap().detail = "import".into();
    }
    if !seen.insert(real.clone()) || hop == HOPS {
        return;
    }
    let (home, folder) = (list.home.to_path_buf(), real.parent().map(Path::to_path_buf).unwrap_or_default());
    for import in imports(&fs::read_to_string(&real).unwrap_or_default()) {
        let target = import.strip_prefix("~/").map_or_else(|| folder.join(&import), |rest| home.join(rest));
        if target.is_file() {
            memory(list, &target, seen, hop + 1);
        }
    }
}

// An import is a word that begins with @ outside of code.
fn imports(text: &str) -> Vec<String> {
    let (mut found, mut fenced) = (Vec::new(), false);
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            let plain = line.split('`').step_by(2).flat_map(str::split_whitespace);
            found.extend(plain.filter_map(|word| word.strip_prefix('@')).filter(|word| word.contains(['/', '.'])).map(String::from));
        }
    }
    found
}

// --- Codex ---

fn codex(list: &mut List, folder: &Path, project: Option<&Path>) {
    let settings = list.settings(&folder.join("config.toml"), true);
    guide(list, folder);
    let mut skills = list.skills(&folder.join("skills"));
    list.scope = Scope::Computer;
    skills.end = list.skills(&list.home.join(".agents/skills")).end.max(skills.end);
    skills.end = list.skills(Path::new("/etc/codex/skills")).end.max(skills.end);
    list.scope = Scope::BuiltIn;
    let supplied = list.skills(&folder.join("skills/.system"));
    for skill in &mut list.found[supplied.clone()] {
        skill.editable = false;
    }
    switch_skills(&mut list.found[skills.start..supplied.end], &settings);
    list.scope = Scope::Account;
    let trusted = settings.tree["hooks"]["state"].clone();
    let hooks = list.settings(&folder.join("hooks.json"), true);
    list.hooks(&hooks, Some(&trusted));
    list.servers(&settings, &settings.tree["mcp_servers"].clone(), true, enabled, true);

    let Some(project) = project else { return };
    list.scope = Scope::Project;
    let root = project.ancestors().find(|f| f.join(".git").exists()).unwrap_or(project);
    for place in down(Some(root), project) {
        guide(list, &place);
        let own = list.skills(&place.join(".agents/skills"));
        switch_skills(&mut list.found[own], &settings);
    }
    let own = list.settings(&project.join(".codex/config.toml"), true);
    list.servers(&own, &own.tree["mcp_servers"].clone(), true, enabled, true);
    let hooks = list.settings(&project.join(".codex/hooks.json"), true);
    list.hooks(&hooks, Some(&trusted));
}

fn enabled(_: &str, server: &Value) -> ResourceState {
    if server["enabled"] == false { ResourceState::Off } else { ResourceState::On }
}

// Codex reads only the first file with content in each folder.
fn guide(list: &mut List, folder: &Path) {
    let replaced = filled(&folder.join("AGENTS.override.md"));
    if replaced {
        list.instructions(&folder.join("AGENTS.override.md"));
    }
    if list.instructions(&folder.join("AGENTS.md")) && replaced {
        list.found.last_mut().unwrap().state = ResourceState::Off;
    }
}

fn switch_skills(skills: &mut [Resource], settings: &Settings) {
    let entries = settings.tree["skills"]["config"].as_array().cloned().unwrap_or_default();
    for skill in skills {
        let meant = |e: &&Value| e["name"] == skill.name.as_str() || e["path"].as_str().is_some_and(|p| p == skill.path || Some(p) == skill.source.as_deref());
        if entries.iter().find(meant).is_some_and(|e| e["enabled"] == false) {
            skill.state = ResourceState::Off;
        }
        skill.switch = settings.source.clone();
    }
}

// --- Antigravity ---

fn antigravity(list: &mut List, folder: &Path, project: Option<&Path>) {
    let config = folder.join("config");
    list.settings(&folder.join("antigravity-cli/settings.json"), true);
    for place in [folder, &config] {
        list.instructions(&place.join("AGENTS.md"));
        list.instructions(&place.join("GEMINI.md"));
    }
    marked_rules(list, &config.join("rules"));
    let own = list.skills(&config.join("skills"));
    let names: HashSet<String> = list.found[own].iter().map(|skill| skill.name.clone()).collect();
    list.scope = Scope::Computer;
    let shared = list.skills(&list.home.join(".agents/skills"));
    // A skill of the tool itself wins over a shared one with the same name.
    for skill in list.found[shared].iter_mut().filter(|skill| names.contains(&skill.name)) {
        skill.state = ResourceState::Off;
    }
    list.scope = Scope::Account;
    named_hooks(list, &config);
    named_servers(list, &config);

    let Some(project) = project else { return };
    list.scope = Scope::Project;
    let root = project.ancestors().find(|f| f.join(".git").exists()).unwrap_or(project);
    for place in down(Some(root), project) {
        for folder in [place.clone(), place.join(".agents")] {
            list.instructions(&folder.join("AGENTS.md"));
            list.instructions(&folder.join("GEMINI.md"));
        }
        marked_rules(list, &place.join(".agents/rules"));
        list.skills(&place.join(".agents/skills"));
    }
    named_hooks(list, &project.join(".agents"));
    named_servers(list, &project.join(".agents"));
}

// The head of a rule says when it applies. The tool ignores a rule without one.
fn marked_rules(list: &mut List, folder: &Path) {
    for path in below(folder).into_iter().filter(|p| p.extension().is_some_and(|e| e == "md")) {
        let text = fs::read_to_string(&path).unwrap_or_default();
        list.instructions(&path);
        list.found.last_mut().unwrap().state = match field(&text, "trigger").as_deref() {
            Some("always_on") => ResourceState::On,
            Some(_) => ResourceState::Unknown,
            None => ResourceState::Off,
        };
    }
}

// Every hook has a name here, and the matcher is only there for tools.
fn named_hooks(list: &mut List, folder: &Path) {
    let from = list.settings(&folder.join("hooks.json"), true);
    for (name, hook) in from.tree.as_object().into_iter().flatten() {
        for (event, entries) in hook.as_object().into_iter().flatten() {
            for entry in entries.as_array().into_iter().flatten() {
                let commands = entry["hooks"].as_array().map_or(std::slice::from_ref(entry), Vec::as_slice);
                for command in commands {
                    let added = list.add(ResourceKind::Hook, &format!("{name} {event}"), Path::new(&from.shown));
                    added.detail = command["command"].as_str().unwrap_or_default().into();
                    if hook["enabled"] == false {
                        added.state = ResourceState::Off;
                    }
                }
            }
        }
    }
}

fn named_servers(list: &mut List, folder: &Path) {
    let from = list.settings(&folder.join("mcp_config.json"), true);
    let state = |_: &str, server: &Value| if server["disabled"] == true { ResourceState::Off } else { ResourceState::On };
    list.servers(&from, &from.tree["mcpServers"].clone(), true, state, true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::AccountId;
    use std::os::unix::fs::symlink;

    fn put(home: &Path, path: &str, text: &str) {
        let path = home.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn list(home: &Path, tool: Tool, folder: &str, project: Option<&Path>) -> Vec<Resource> {
        let account = Account { id: AccountId("a".into()), tool, home: home.join(folder).display().to_string(), name: "a".into(), linked: true };
        LocalSetup { home: home.into() }.resources(&account, project)
    }

    fn find<'a>(all: &'a [Resource], kind: ResourceKind, name: &str) -> &'a Resource {
        all.iter().find(|r| r.kind == kind && r.name == name).unwrap_or_else(|| panic!("{name} in {all:#?}"))
    }

    #[test]
    fn claude_code_is_listed_with_links_imports_and_switches() {
        let folder = tempfile::tempdir().unwrap();
        let home = &folder.path().canonicalize().unwrap();
        put(home, "ai/CLAUDE.md", "@~/ai/profile.md\n`@~/ai/not.md`\n");
        put(home, "ai/profile.md", "Me");
        put(home, "ai/not.md", "x");
        put(home, "ai/settings.json", r#"{"skillOverrides":{"plan":"off"},"hooks":{"SessionStart":[{"matcher":"startup","hooks":[{"command":"note.sh"}]}]}}"#);
        put(home, "ai/skills/plan/SKILL.md", "---\nname: plan\n---\n");
        put(home, ".claude-2/.claude.json", r#"{"mcpServers":{"web":{"command":"/nowhere/x","args":["--token=abcdef"]}}}"#);
        put(home, "work/AGENTS.md", "x");
        symlink(home.join("ai/CLAUDE.md"), home.join(".claude-2/CLAUDE.md")).unwrap();
        symlink(home.join("ai/settings.json"), home.join(".claude-2/settings.json")).unwrap();
        fs::create_dir(home.join(".claude-2/skills")).unwrap();
        symlink(home.join("ai/skills/plan"), home.join(".claude-2/skills/plan")).unwrap();
        symlink(home.join("gone"), home.join(".claude-2/skills/lost")).unwrap();
        let all = list(home, Tool::Claude, ".claude-2", Some(&home.join("work")));
        let main = find(&all, ResourceKind::Instructions, "CLAUDE.md");
        assert!(main.linked && main.source.as_deref() == home.join("ai/CLAUDE.md").to_str());
        assert_eq!(find(&all, ResourceKind::Instructions, "profile.md").detail, "import");
        assert!(!all.iter().any(|r| r.name == "not.md"));
        assert_eq!(find(&all, ResourceKind::Instructions, "AGENTS.md").scope, Scope::Project);
        let skill = find(&all, ResourceKind::Skill, "plan");
        assert_eq!((skill.state, skill.switch.as_deref()), (ResourceState::Off, home.join("ai/settings.json").to_str()));
        assert_eq!(find(&all, ResourceKind::Skill, "lost").fault, Some(Fault::BrokenLink));
        assert_eq!(find(&all, ResourceKind::Hook, "SessionStart startup").detail, "note.sh");
        put(home, "work/.claude/settings.json", r#"{"skillOverrides":{"plan":"on"}}"#);
        let near = list(home, Tool::Claude, ".claude-2", Some(&home.join("work")));
        assert_eq!((find(&near, ResourceKind::Skill, "plan").state, &find(&near, ResourceKind::Skill, "plan").switch), (ResourceState::On, &None));
        let server = find(&all, ResourceKind::Mcp, "web");
        assert_eq!((server.fault, server.editable, server.switch.is_some()), (Some(Fault::ProgramMissing), false, false));
        assert!(!server.detail.contains("abcdef"), "{}", server.detail);
    }

    #[test]
    fn codex_follows_overrides_trust_and_switches() {
        let folder = tempfile::tempdir().unwrap();
        let home = &folder.path().canonicalize().unwrap();
        let hooks = home.join(".codex/hooks.json");
        let config =
            format!("[mcp_servers.web]\ncommand = \"sh\"\nenabled = false\n\n[hooks.state.\"{}:session_start:0:0\"]\ntrusted_hash = \"x\"\n", hooks.display());
        put(home, ".codex/config.toml", &config);
        put(home, ".codex/hooks.json", r#"{"hooks":{"SessionStart":[{"hooks":[{"command":"a"},{"command":"b"}]}]}}"#);
        put(home, ".codex/AGENTS.md", "x");
        put(home, ".codex/AGENTS.override.md", "x");
        put(home, ".agents/skills/plan/SKILL.md", "x");
        put(home, "repo/.git/HEAD", "x");
        put(home, "repo/AGENTS.md", "x");
        put(home, "repo/in/AGENTS.md", "x");
        put(home, "AGENTS.md", "outside of the repository");
        let all = list(home, Tool::Codex, ".codex", Some(&home.join("repo/in")));
        assert_eq!(find(&all, ResourceKind::Instructions, "AGENTS.md").state, ResourceState::Off);
        assert_eq!(all.iter().filter(|r| r.scope == Scope::Project && r.kind == ResourceKind::Instructions).count(), 2);
        assert_eq!(all.iter().filter(|r| r.kind == ResourceKind::Hook).map(|r| r.state).collect::<Vec<_>>(), [ResourceState::On, ResourceState::Unknown]);
        assert_eq!(find(&all, ResourceKind::Mcp, "web").state, ResourceState::Off);
        assert_eq!(find(&all, ResourceKind::Skill, "plan").scope, Scope::Computer);
    }

    #[test]
    fn antigravity_reads_named_hooks_and_marked_rules() {
        let folder = tempfile::tempdir().unwrap();
        let home = &folder.path().canonicalize().unwrap();
        put(
            home,
            ".gemini/config/hooks.json",
            r#"{"note":{"SessionStart":[{"command":"a"}]},"gate":{"enabled":false,"PreToolUse":[{"matcher":"x","hooks":[{"command":"b"}]}]}}"#,
        );
        put(home, ".gemini/config/skills/plan/SKILL.md", "x");
        put(home, ".agents/skills/plan/SKILL.md", "x");
        put(home, "work/.agents/rules/a.md", "---\ntrigger: always_on\n---\n");
        put(home, "work/.agents/rules/b.md", "x");
        let all = list(home, Tool::Antigravity, ".gemini", Some(&home.join("work")));
        let hook = |name| find(&all, ResourceKind::Hook, name);
        assert_eq!((hook("note SessionStart").detail.as_str(), hook("gate PreToolUse").detail.as_str()), ("a", "b"));
        assert_eq!((hook("note SessionStart").state, hook("gate PreToolUse").state), (ResourceState::On, ResourceState::Off));
        let rule = |name| find(&all, ResourceKind::Instructions, name).state;
        assert_eq!((rule("a.md"), rule("b.md")), (ResourceState::On, ResourceState::Off));
        assert_eq!(all.iter().filter(|r| r.name == "plan").map(|r| r.state).collect::<Vec<_>>(), [ResourceState::On, ResourceState::Off]);
    }

    #[test]
    fn a_switch_changes_only_its_own_lines() {
        let folder = tempfile::tempdir().unwrap();
        let home = &folder.path().canonicalize().unwrap();
        let setup = LocalSetup { home: home.clone() };
        let config = "# mine\nmodel = 'x'   # keep\n\n[mcp_servers.web]\ncommand = \"sh\"\n";
        put(home, ".codex/config.toml", config);
        put(home, ".agents/skills/plan/SKILL.md", "x");
        for (kind, name) in [(ResourceKind::Mcp, "web"), (ResourceKind::Skill, "plan")] {
            let resource = find(&list(home, Tool::Codex, ".codex", None), kind, name).clone();
            let off = setup.switched(Tool::Codex, &resource, false, config).unwrap();
            assert!(off.starts_with("# mine\nmodel = 'x'   # keep\n") && off.contains("enabled = false"), "{off}");
            put(home, ".codex/config.toml", &off);
            assert_eq!(find(&list(home, Tool::Codex, ".codex", None), kind, name).state, ResourceState::Off);
            assert_eq!(setup.switched(Tool::Codex, &resource, true, &off).unwrap(), config);
            put(home, ".codex/config.toml", config);
        }
        put(home, ".gemini/config/mcp_config.json", "{\n  \"mcpServers\": {\n    \"web\": {\n      \"command\": \"sh\"\n    }\n  }\n}\n");
        put(home, ".claude/settings.json", "{\n  \"b\": 1,\n  \"a\": 2\n}\n");
        put(home, ".claude/skills/plan/SKILL.md", "x");
        for (tool, place, kind, name) in [(Tool::Antigravity, ".gemini", ResourceKind::Mcp, "web"), (Tool::Claude, ".claude", ResourceKind::Skill, "plan")] {
            let resource = find(&list(home, tool, place, None), kind, name).clone();
            let path = resource.switch.clone().unwrap();
            let before = fs::read_to_string(&path).unwrap();
            let off = setup.switched(tool, &resource, false, &before).unwrap();
            fs::write(&path, &off).unwrap();
            assert_eq!(find(&list(home, tool, place, None), kind, name).state, ResourceState::Off);
            assert_eq!(setup.switched(tool, &resource, true, &off).unwrap(), before);
        }
    }

    #[test]
    fn a_saved_file_keeps_its_secret_and_its_link() {
        let folder = tempfile::tempdir().unwrap();
        let home = &folder.path().canonicalize().unwrap();
        put(home, "a.json", r#"{"env":{"TOKEN":"abcdef"},"x":1}"#);
        let setup = LocalSetup { home: home.clone() };
        let path = home.join("a.json").display().to_string();
        let disk = setup.read(&path).unwrap().unwrap();
        assert!(!disk.text.contains("abcdef"));
        setup.write(&path, &disk.text.replace(":1", ":2"), Some(&disk.version)).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"env":{"TOKEN":"abcdef"},"x":2}"#);
        assert_eq!(setup.write(&path, "{", Some(&disk.version)).unwrap_err().code, "setup_unreadable");
    }
}
