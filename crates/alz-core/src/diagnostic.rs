//! Diagnostics as values (decision-26, spec §10.1): a level, a code, a place and a message, with
//! a `Display` that gives the one line `<level> [<code>] <where>: <message>`. Nothing here prints.
//!
//! A diagnostic takes untrusted text only through the text classes of [`crate::Stripped`],
//! [`crate::QuotedKey`] and [`crate::Escaped`]: a [`Message`] is built from literals (`&'static
//! str`), those three types, whole numbers and [`Printable`] domain values, and a [`Where`] holds
//! stripped text. So a message that holds raw input does not compile, and the rendered line holds
//! no control or format character and no line feed.

use std::fmt;
use std::num::NonZeroU32;

use crate::untrusted_text::{Escaped, Quoted, QuotedKey, Stripped};

/// How serious a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    /// A problem that fails the command (exit code 1).
    Error,
    /// A problem that is reported and does not fail the command.
    Warning,
    /// What a command did or found that is no problem; it never changes the exit code (§10.1).
    Note,
}

impl Level {
    /// The word the diagnostic line starts with.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The short kebab-case name of a kind of problem. The spec gives each code and the code is part
/// of the contract (§10.1). A later phase adds a variant for each code it emits, and the
/// exhaustive match in [`Code::as_str`] makes that a compile error wherever it must be handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Code {
    /// A YAML file that cannot be read or breaks a limit (§7.13 "YAML limits").
    Yaml,
    /// A YAML tag outside the 1.2 core set (§7.13 "YAML limits").
    YamlTag,
    /// A layer that is missing, malformed or whose `layer.yaml` breaks the schema (§5.1).
    Layer,
    /// A repository's stack manifest that breaks the schema (§5.2).
    Manifest,
    /// A repository without a `layer.yaml` (§5.2).
    NoManifest,
    /// An invalid `layer.lock` (§5.3).
    Lock,
    /// A layer source that cannot be used, such as a `git:` URL that holds credentials (§5.2).
    Source,
    /// A layer cache that cannot be used or whose entry no longer matches (§5.3, §6).
    Cache,
    /// An index entry of the layer cache that cannot be written, a warning (§6).
    CacheIndex,
    /// A `.env` file in a layer (§5.3 "`.env` files").
    EnvFile,
    /// `HOME` is not an absolute path, so neither account file is read (§7.13).
    AccountHome,
    /// `accounts.yaml` or `allowed.yaml` ignored by §7.13 "Both files", or not valid YAML.
    AccountFileIgnored,
    /// An `XDG_CONFIG_HOME` or `XDG_STATE_HOME` that is not absolute (§7.13).
    AccountXdgRelative,
    /// `accounts.yaml` inside a git work tree (§7.13).
    AccountFileInWorkTree,
    /// `accounts.yaml`'s top level, or its `folders`, is not a mapping (§7.13).
    AccountConfigShape,
    /// An unknown key in `accounts.yaml` (§7.13).
    AccountConfigKey,
    /// A `default_name` that is not an account name (§7.13).
    AccountConfigDefaultName,
    /// A `default_name` that is also an account folder's name (§7.13).
    AccountDefaultNameFolder,
    /// An ignored `folders` key or entry of `accounts.yaml` (§7.13).
    AccountConfigFolder,
    /// Two `folders` keys that resolve to one directory with different accounts (§7.13).
    AccountConfigDuplicate,
    /// `allowed.yaml`'s top level is not a list (§7.13).
    AccountAllowedShape,
    /// An ignored `allowed.yaml` entry, or entries with the same root (§7.13).
    AccountAllowedEntry,
    /// A `layer.yaml` on the root walk that cannot be used (§7.13 "Paths").
    AccountManifest,
    /// An account variable set outside alz (§7.13 "Values set outside alz").
    AccountForeign,
    /// An `account` declaration that its layer may not make, reported and not applied (§7.13).
    AccountDeclarationIgnored,
    /// An allowed repository whose layers now declare another map or source (§7.13 "Trust").
    AccountChanged,
    /// A refusal of `alz account allow`, or the note of `alz build` and `alz check` (§7.13).
    AccountAllow,
    /// A git that alz refuses: older than the minimum version, or not started (§6 "Git
    /// subprocesses").
    Git,
    /// Two layers of the stack with one name (§6 step 2).
    DuplicateLayer,
    /// A layer that is more public than one before it in the stack (§3.1, §6 step 2).
    Visibility,
    /// A Markdown file whose frontmatter block is not closed or is not a mapping (§4.1, §7.13).
    Frontmatter,
    /// An instruction file's unknown field or `mode` (§7.1).
    Instructions,
    /// An agent's schema: name, description, a tool or skill entry, a native key with a neutral
    /// field (§7.2).
    Agent,
    /// A second base definition of an agent (§7.2).
    AgentDuplicate,
    /// An overlay's `extends` or `mode`, or an edit that cannot apply (§7.2).
    AgentOverlay,
    /// An overlay that replaces the whole body of an agent, a warning (§7.2).
    AgentReplace,
    /// An overlay that widens a tool, or `allow_widen` in a public layer (§7.2).
    ToolWiden,
    /// A skill directory without `SKILL.md`, a name that is not kebab-case or not the directory's,
    /// or a missing description (§7.3).
    Skill,
    /// A command's schema (§7.4).
    Command,
    /// A skill and a command with one name in one layer (§7.4).
    SkillCommandClash,
    /// A `provides_slots` entry without its skill, or a `requires_slots` entry that is not a skill
    /// name (§7.3).
    Slot,
    /// A slot that no layer fills: an error with `strict_slots: true`, else a warning (§7.3).
    SlotMissing,
    /// An agent that preloads a command (§7.3, §7.4).
    SlotCommand,
    /// A rule's schema (§7.10).
    Rule,
    /// A hook's schema, an id that a more general layer already uses, or a disable entry with
    /// other fields (§7.5).
    Hooks,
    /// A locked hook that a more specific layer disables (§7.5).
    HookLocked,
    /// The schema of `permissions.yaml` (§7.6).
    Permissions,
    /// A deny rule of a more general layer that a more specific layer removes, or a `default_mode`
    /// looser than a floor (§7.6).
    PermissionFloor,
    /// An allow rule that the merged deny list holds too, a warning: deny wins (§7.6).
    PermissionShadowed,
    /// The schema of `settings.yaml`: a top-level key that is not a target, a target whose value is
    /// not a mapping, or a key of a first-class item (§7.9).
    Settings,
    /// The schema of `mcp.yaml`: a key that is not a server id, a definition that breaks its
    /// schema, or an `mcp.enable` entry that no layer defines (§7.7).
    Mcp,
    /// The schema of `models.yaml`: an unknown field, or an alias key that is not a target (§7.8).
    Models,
    /// A `forbid_patterns` match in a public layer, or an entry that is refused (§9.2).
    LeakForbid,
    /// A value that looks like a token (§7.7, §9.2).
    LeakSecret,
    /// An email address in a public layer, a warning (§9.2).
    LeakEmail,
    /// A private host name in a public layer, a warning (§9.2).
    LeakHost,
    /// A protected or malformed variable name, or a list or map of variables that cannot be
    /// checked (§7.9).
    ProtectedVariable,
    /// A passthrough file, a warning for each use, or a file below a folder of `targets/` that is
    /// not a known target, an error (§7.11, §4.1).
    Passthrough,
    /// Two generated files whose paths differ only by ASCII case or Unicode normalisation, or a
    /// generated path that holds a file alz does not own (§4.3).
    Collision,
    /// In `alz check`, a generated file that is missing, differs or is stale, and a lock that is
    /// out of date (§10.3).
    Check,
    /// In `alz explain`, a name the merged result does not have (§10.3).
    Explain,
    /// In `alz ls --live`, a probe that failed or a built item Claude did not load (§10.3).
    Ls,
    /// The repository could not be listed or written: a failure of the operating system, or a
    /// change under the writer's hands (§4.3 "Writing").
    Write,
    /// A generated path that a protected pattern covers, a warning (§4.5).
    Protected,
    /// A file copied from a layer that starts with `#!` and holds a carriage return, a warning
    /// (§4.3 "Line ends").
    LineEnds,
    /// An `AGENTS.md` longer than `instructions_max_lines` or `instructions_max_bytes`, its Commits
    /// section included (§7.1).
    Budget,
    /// A layer that declares `commit_identity` and may not, or several client layers that do
    /// (§7.12).
    Identity,
    /// A layer that declares `account` and may not, or several client layers that do (§7.13).
    Account,
    /// Several client layers, so a `memory.id` has no client segment for its store (§7.14).
    Memory,
    /// An agent Claude cannot be given: an empty tools list, or a model that is not a Claude model
    /// value (§8.1).
    ClaudeAgent,
    /// Memory notes in an account folder that the project store lacks, a warning (§7.14
    /// "Migrating existing memory").
    MemoryMigrate,
    /// `alz memory use` refuses: no repository, no usable manifest or no `memory.id` (§7.14
    /// "Memory mode").
    MemoryUse,
    /// The workflow section of a layer's `layer.yaml` merged across the stack: a looser value that
    /// no override lists, a change to a locked key (errors), and each override and unused override
    /// entry (warnings) (§7.15).
    Workflow,
    /// A `block_reads_outside` floor together with `memory`, a warning (§7.14, §8.1).
    ClaudeMemory,
    /// An agent tool with a scope, which Claude cannot keep, a warning (§8.1).
    ToolScope,
    /// A hook with `on_fail: deny` on an event where Claude cannot block, or cannot block on a
    /// crash, a warning (§8.1).
    HookOnFail,
    /// A target that has no adapter, such as `codex` (§8).
    Target,
    /// A reference to a more general layer that is not there: an overlay or `extend` rule without
    /// a base, and the like (§10.1). `alz lint` checks one layer alone and leaves it out.
    Unresolved,
    /// `--adopt` without a repo layer inside the repository, or a problem of the adoption plan
    /// (§4.3).
    Adopt,
    /// A line that Claude printed on its standard error, or as text that is not JSON, during
    /// `alz ls --live` (§10.3).
    Claude,
    /// A finding of the documentation check, an allow entry that keeps no finding back, a file
    /// or folder it cannot read, or a manifest without `docs` for `alz check docs` (§9.5,
    /// §10.3).
    Docs,
    /// A finding of a spec command (§9.6 "Findings"), or a spec store file or folder it cannot
    /// read.
    Spec,
}

impl Code {
    /// The code as the diagnostic line prints it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Yaml => "yaml",
            Self::YamlTag => "yaml-tag",
            Self::Layer => "layer",
            Self::Manifest => "manifest",
            Self::NoManifest => "no-manifest",
            Self::Lock => "lock",
            Self::Source => "source",
            Self::Cache => "cache",
            Self::CacheIndex => "cache-index",
            Self::EnvFile => "env-file",
            Self::AccountHome => "account-home",
            Self::AccountFileIgnored => "account-file-ignored",
            Self::AccountXdgRelative => "account-xdg-relative",
            Self::AccountFileInWorkTree => "account-file-in-work-tree",
            Self::AccountConfigShape => "account-config-shape",
            Self::AccountConfigKey => "account-config-key",
            Self::AccountConfigDefaultName => "account-config-default-name",
            Self::AccountDefaultNameFolder => "account-default-name-folder",
            Self::AccountConfigFolder => "account-config-folder",
            Self::AccountConfigDuplicate => "account-config-duplicate",
            Self::AccountAllowedShape => "account-allowed-shape",
            Self::AccountAllowedEntry => "account-allowed-entry",
            Self::AccountManifest => "account-manifest",
            Self::AccountForeign => "account-foreign",
            Self::AccountDeclarationIgnored => "account-declaration-ignored",
            Self::AccountChanged => "account-changed",
            Self::AccountAllow => "account-allow",
            Self::Git => "git",
            Self::DuplicateLayer => "duplicate-layer",
            Self::Visibility => "visibility",
            Self::Frontmatter => "frontmatter",
            Self::Instructions => "instructions",
            Self::Agent => "agent",
            Self::AgentDuplicate => "agent-duplicate",
            Self::AgentOverlay => "agent-overlay",
            Self::AgentReplace => "agent-replace",
            Self::ToolWiden => "tool-widen",
            Self::Skill => "skill",
            Self::Command => "command",
            Self::SkillCommandClash => "skill-command-clash",
            Self::Slot => "slot",
            Self::SlotMissing => "slot-missing",
            Self::SlotCommand => "slot-command",
            Self::Rule => "rule",
            Self::Hooks => "hooks",
            Self::HookLocked => "hook-locked",
            Self::Permissions => "permissions",
            Self::PermissionFloor => "permission-floor",
            Self::PermissionShadowed => "permission-shadowed",
            Self::Settings => "settings",
            Self::Mcp => "mcp",
            Self::Models => "models",
            Self::LeakForbid => "leak-forbid",
            Self::LeakSecret => "leak-secret",
            Self::LeakEmail => "leak-email",
            Self::LeakHost => "leak-host",
            Self::ProtectedVariable => "protected-variable",
            Self::Passthrough => "passthrough",
            Self::Collision => "collision",
            Self::Check => "check",
            Self::Explain => "explain",
            Self::Ls => "ls",
            Self::Write => "write",
            Self::Protected => "protected",
            Self::LineEnds => "line-ends",
            Self::Budget => "budget",
            Self::Identity => "identity",
            Self::Account => "account",
            Self::Memory => "memory",
            Self::MemoryMigrate => "memory-migrate",
            Self::MemoryUse => "memory-use",
            Self::ClaudeAgent => "claude-agent",
            Self::Workflow => "workflow",
            Self::ClaudeMemory => "claude-memory",
            Self::ToolScope => "tool-scope",
            Self::HookOnFail => "hook-on-fail",
            Self::Target => "target",
            Self::Unresolved => "unresolved",
            Self::Adopt => "adopt",
            Self::Claude => "claude",
            Self::Docs => "docs",
            Self::Spec => "spec",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A line and a column in a file, both counted from 1, the column in characters (§10.1). The
/// type holds no zero, so a position the spec cannot write is not a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position {
    line: NonZeroU32,
    column: NonZeroU32,
}

impl Position {
    /// Line 1, column 1.
    pub const FIRST: Self = Self {
        line: NonZeroU32::MIN,
        column: NonZeroU32::MIN,
    };

    /// The position, or `None` when `line` or `column` is 0.
    #[must_use]
    pub fn new(line: u32, column: u32) -> Option<Self> {
        Some(Self {
            line: NonZeroU32::new(line)?,
            column: NonZeroU32::new(column)?,
        })
    }

    /// The line, counted from 1.
    #[must_use]
    pub const fn line(self) -> u32 {
        self.line.get()
    }
}

impl fmt::Display for Position {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.line, self.column)
    }
}

/// The file or path a diagnostic is about. Each name is stripped text: a layer name and a file
/// name come from the input until the validated types of R2.5 and R2.6 narrow them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    /// A file of a layer, printed `<layer>:<path>`. `layer` is the layer's name, or, while the
    /// name is not known, the layer directory or stack entry as it was given.
    LayerFile {
        /// The layer's name, or the directory or entry as it was given.
        layer: Stripped,
        /// The file's path inside the layer.
        path: Stripped,
    },
    /// A file of the repository, such as `layer.yaml` or `layer.lock`, as a path from its root.
    RepositoryFile(Stripped),
    /// A file of the repository at a line, printed `<path>:<line>` (the findings of the docs and
    /// spec checks, §9.5 and §9.6 "Findings").
    RepositoryLine {
        /// The file's path from the repository root.
        path: Stripped,
        /// The line, counted from 1.
        line: NonZeroU32,
    },
    /// A path the person typed, as it was given.
    Given(Stripped),
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LayerFile { layer, path } => write!(formatter, "{layer}:{path}"),
            Self::RepositoryLine { path, line } => write!(formatter, "{path}:{line}"),
            Self::RepositoryFile(path) | Self::Given(path) => path.fmt(formatter),
        }
    }
}

/// Where a problem is: a [`Place`] with, for a YAML or JSON error, a [`Position`] in it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Where {
    place: Place,
    position: Option<Position>,
}

impl Where {
    /// A file of a layer, `<layer>:<path>`.
    #[must_use]
    pub fn layer_file(layer: Stripped, path: Stripped) -> Self {
        Self::of(Place::LayerFile { layer, path })
    }

    /// A file of the repository, by its path from the repository root.
    #[must_use]
    pub fn repository_file(path: Stripped) -> Self {
        Self::of(Place::RepositoryFile(path))
    }

    /// A line of a file of the repository, printed `<path>:<line>`.
    #[must_use]
    pub fn repository_line(path: Stripped, line: NonZeroU32) -> Self {
        Self::of(Place::RepositoryLine { path, line })
    }

    /// A path as the person typed it.
    #[must_use]
    pub fn given(path: Stripped) -> Self {
        Self::of(Place::Given(path))
    }

    /// The same place, at a line and a column.
    #[must_use]
    pub fn at(self, position: Position) -> Self {
        Self {
            position: Some(position),
            ..self
        }
    }

    /// The path inside its layer, when the place is a file of a layer.
    pub(crate) const fn layer_path(&self) -> Option<&Stripped> {
        match &self.place {
            Place::LayerFile { path, .. } => Some(path),
            Place::RepositoryFile(_) | Place::RepositoryLine { .. } | Place::Given(_) => None,
        }
    }

    const fn of(place: Place) -> Self {
        Self {
            place,
            position: None,
        }
    }
}

impl fmt::Display for Where {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.place.fmt(formatter)?;
        self.position
            .map_or(Ok(()), |position| write!(formatter, ":{position}"))
    }
}

pub(crate) mod sealed {
    /// Only this crate decides which types are printable.
    pub trait Sealed {}
}

/// A validated domain value whose alphabet is printable ASCII, such as a target, account or layer
/// name or a git ref, which can go into a message as it is. Sealed: only this crate implements
/// it, for types whose constructor refuses every other character.
pub trait Printable: sealed::Sealed {
    /// The value's text, which holds printable ASCII only.
    fn printable(&self) -> &str;
}

/// One piece of a [`Message`]. A value of this type comes from a literal, from one of the text
/// classes, from a whole number or from a [`Printable`] value, and from nothing else: there is no
/// conversion from `String`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessagePart(Piece);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Literal(Stripped),
    Stripped(Stripped),
    Key(QuotedKey),
    Quoted(Quoted),
    Escaped(Escaped),
    Number(u64),
}

impl MessagePart {
    /// A validated domain value, printed as it is.
    #[must_use]
    pub fn printable(value: &impl Printable) -> Self {
        // The value's alphabet is printable ASCII; stripping it again costs nothing and keeps the
        // guarantee unconditional.
        Self(Piece::Stripped(Stripped::from_untrusted(value.printable())))
    }
}

impl From<&'static str> for MessagePart {
    /// A literal of the program. Control and format characters in it are removed too, so a
    /// literal cannot break the one-line rule either.
    fn from(literal: &'static str) -> Self {
        Self(Piece::Literal(Stripped::from_untrusted(literal)))
    }
}

impl From<Stripped> for MessagePart {
    fn from(text: Stripped) -> Self {
        Self(Piece::Stripped(text))
    }
}

impl From<QuotedKey> for MessagePart {
    fn from(key: QuotedKey) -> Self {
        Self(Piece::Key(key))
    }
}

impl From<Quoted> for MessagePart {
    fn from(text: Quoted) -> Self {
        Self(Piece::Quoted(text))
    }
}

impl From<Escaped> for MessagePart {
    fn from(text: Escaped) -> Self {
        Self(Piece::Escaped(text))
    }
}

impl From<u64> for MessagePart {
    fn from(number: u64) -> Self {
        Self(Piece::Number(number))
    }
}

impl From<u32> for MessagePart {
    fn from(number: u32) -> Self {
        Self(Piece::Number(u64::from(number)))
    }
}

impl From<usize> for MessagePart {
    /// A count or an index; a value past `u64::MAX`, which no platform has, saturates.
    fn from(number: usize) -> Self {
        Self(Piece::Number(u64::try_from(number).unwrap_or(u64::MAX)))
    }
}

impl fmt::Display for MessagePart {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Piece::Literal(text) | Piece::Stripped(text) => text.fmt(formatter),
            Piece::Key(key) => key.fmt(formatter),
            Piece::Quoted(text) => text.fmt(formatter),
            Piece::Escaped(text) => text.fmt(formatter),
            Piece::Number(number) => number.fmt(formatter),
        }
    }
}

/// What is wrong, on one line. It is built only from [`MessagePart`]s, so it takes untrusted text
/// only as [`Stripped`], [`QuotedKey`] or [`Escaped`], and a `String` is refused at compile time:
///
/// ```
/// use alz_core::{Message, QuotedKey};
///
/// let message = Message::new("unknown field ")
///     .then(QuotedKey::from_untrusted("colour"))
///     .then(" at item ")
///     .then(3_usize);
/// assert_eq!(message.to_string(), "unknown field 'colour' at item 3");
/// ```
///
/// ```compile_fail
/// use alz_core::Message;
///
/// let from_the_input: String = std::env::args().collect();
/// let _ = Message::new("unknown field ").then(from_the_input);
/// ```
///
/// ```compile_fail
/// use alz_core::Message;
///
/// let from_the_input = String::from("unknown field");
/// let _ = Message::new(from_the_input);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message(Vec<MessagePart>);

impl Message {
    /// A message that starts with `first`, usually a literal.
    #[must_use]
    pub fn new(first: impl Into<MessagePart>) -> Self {
        Self(vec![first.into()])
    }

    /// The message with `part` added at its end.
    #[must_use]
    pub fn then(mut self, part: impl Into<MessagePart>) -> Self {
        self.0.push(part.into());
        self
    }

    /// The message followed by all of `later`.
    #[must_use]
    pub fn and(mut self, later: Self) -> Self {
        self.0.extend(later.0);
        self
    }
}

impl From<&'static str> for Message {
    fn from(literal: &'static str) -> Self {
        Self::new(literal)
    }
}

impl fmt::Display for Message {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|part| part.fmt(formatter))
    }
}

/// One problem: `<level> [<code>] <where>: <message>`, without `<where>: ` when nothing can be
/// located.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    level: Level,
    code: Code,
    at: Option<Where>,
    message: Message,
    reach: Reach,
}

/// Whether a problem with a layer source only means that the source is not fetched or resolved
/// yet, which `alz init` reports as a note instead of a warning (§10.3 `init`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// Any other problem.
    Other,
    /// The source is not there to read yet: a missing directory, a failed fetch, a ref that does
    /// not resolve.
    NotThereYet,
}

impl Diagnostic {
    /// An error: the command fails.
    #[must_use]
    pub const fn error(code: Code, at: Option<Where>, message: Message) -> Self {
        Self {
            level: Level::Error,
            code,
            at,
            message,
            reach: Reach::Other,
        }
    }

    /// A warning: it is reported and the command goes on.
    #[must_use]
    pub const fn warning(code: Code, at: Option<Where>, message: Message) -> Self {
        Self {
            level: Level::Warning,
            code,
            at,
            message,
            reach: Reach::Other,
        }
    }

    /// A note: what a command found that is no problem. It is reported and changes nothing.
    #[must_use]
    pub const fn note(code: Code, at: Option<Where>, message: Message) -> Self {
        Self {
            level: Level::Note,
            code,
            at,
            message,
            reach: Reach::Other,
        }
    }

    /// The same problem, marked as meaning only that a layer source is not fetched or resolved yet.
    #[must_use]
    pub const fn source_not_there_yet(mut self) -> Self {
        self.reach = Reach::NotThereYet;
        self
    }

    /// Whether the problem only means that a layer source is not fetched or resolved yet.
    #[must_use]
    pub const fn is_source_not_there_yet(&self) -> bool {
        matches!(self.reach, Reach::NotThereYet)
    }

    /// The level of the diagnostic.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.level
    }

    /// The code of the diagnostic.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// Where the diagnostic is, when it can be located.
    pub(crate) const fn at(&self) -> Option<&Where> {
        self.at.as_ref()
    }

    /// The message of the diagnostic, without its level, code and place.
    pub(crate) const fn message(&self) -> &Message {
        &self.message
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} [{}] ", self.level, self.code)?;
        if let Some(at) = &self.at {
            write!(formatter, "{at}: ")?;
        }
        self.message.fmt(formatter)
    }
}

/// Every problem one run found, in the order they were found, so one run reports them all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diagnostics(Vec<Diagnostic>);

impl Diagnostics {
    /// No problem.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// The collection with `diagnostic` added at its end.
    #[must_use]
    pub fn with(mut self, diagnostic: Diagnostic) -> Self {
        self.0.push(diagnostic);
        self
    }

    /// The collection followed by every diagnostic of `later`.
    #[must_use]
    pub fn merge(mut self, later: Self) -> Self {
        self.0.extend(later.0);
        self
    }

    /// The same diagnostics with every error a warning, for a command that goes on after a
    /// problem another command fails on (`alz init`, spec §10.3).
    #[must_use]
    pub fn errors_as_warnings(self) -> Self {
        self.into_iter()
            .map(|mut diagnostic| {
                if diagnostic.level == Level::Error {
                    diagnostic.level = Level::Warning;
                }
                diagnostic
            })
            .collect()
    }

    /// The problems that only mean that a layer source is not there yet, and the others, each in
    /// the order they were found.
    #[must_use]
    pub fn split_source_not_there_yet(self) -> (Self, Self) {
        let (not_there, others): (Vec<_>, Vec<_>) = self
            .0
            .into_iter()
            .partition(Diagnostic::is_source_not_there_yet);
        (Self(not_there), Self(others))
    }

    /// The diagnostics in the order they were found.
    pub fn iter(&self) -> impl Iterator<Item = &Diagnostic> + '_ {
        self.0.iter()
    }

    /// Whether any diagnostic is an error, which fails the command.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.count(Level::Error) > 0
    }

    /// How many diagnostics are errors.
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.count(Level::Error)
    }

    /// How many diagnostics are warnings.
    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.count(Level::Warning)
    }

    fn count(&self, level: Level) -> usize {
        self.iter().filter(|item| item.level == level).count()
    }
}

impl FromIterator<Diagnostic> for Diagnostics {
    fn from_iter<I: IntoIterator<Item = Diagnostic>>(items: I) -> Self {
        Self(items.into_iter().collect())
    }
}

impl IntoIterator for Diagnostics {
    type Item = Diagnostic;
    type IntoIter = std::vec::IntoIter<Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Diagnostics {
    type Item = &'a Diagnostic;
    type IntoIter = std::slice::Iter<'a, Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl fmt::Display for Diagnostics {
    /// Each diagnostic on a line of its own, each line ended by a line feed.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.iter()
            .try_for_each(|diagnostic| writeln!(formatter, "{diagnostic}"))
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{Strategy, any, prop_assert, prop_assert_eq, proptest};

    use super::{
        Code, Diagnostic, Diagnostics, Level, Message, MessagePart, Position, Printable, Where,
        sealed,
    };
    use crate::untrusted_text::{Escaped, QuotedKey, Stripped};

    fn stripped(text: &str) -> Stripped {
        Stripped::from_untrusted(text)
    }

    fn position(line: u32, column: u32) -> Position {
        Position::new(line, column).expect("a position counted from 1")
    }

    #[test]
    fn errors_become_warnings_and_everything_else_stays() {
        let all = Diagnostics::new()
            .with(Diagnostic::error(Code::Layer, None, Message::new("bad")))
            .with(Diagnostic::note(Code::Identity, None, Message::new("fyi")));
        assert_eq!(
            all.errors_as_warnings().to_string(),
            "warning [layer] bad\nnote [identity] fyi\n"
        );
    }

    #[test]
    fn an_error_without_a_location_has_no_where() {
        let diagnostic = Diagnostic::error(Code::NoManifest, None, Message::new("no layer.yaml"));
        assert_eq!(diagnostic.to_string(), "error [no-manifest] no layer.yaml");
    }

    #[test]
    fn a_warning_in_a_repository_file_names_the_path() {
        let diagnostic = Diagnostic::warning(
            Code::Lock,
            Some(Where::repository_file(stripped("layer.lock"))),
            Message::new("stale"),
        );
        assert_eq!(diagnostic.to_string(), "warning [lock] layer.lock: stale");
    }

    #[test]
    fn an_error_in_a_layer_file_prints_the_layer_and_the_path() {
        let diagnostic = Diagnostic::error(
            Code::Layer,
            Some(Where::layer_file(stripped("team"), stripped("layer.yaml"))),
            Message::new("unknown field ").then(QuotedKey::from_untrusted("colour")),
        );
        assert_eq!(
            diagnostic.to_string(),
            "error [layer] team:layer.yaml: unknown field 'colour'"
        );
    }

    #[test]
    fn a_yaml_error_adds_the_line_and_the_column() {
        let at = Where::layer_file(stripped("team"), stripped("layer.yaml")).at(position(3, 14));
        let diagnostic = Diagnostic::error(Code::Yaml, Some(at), Message::new("duplicate key"));
        assert_eq!(
            diagnostic.to_string(),
            "error [yaml] team:layer.yaml:3:14: duplicate key"
        );
    }

    #[test]
    fn a_path_the_person_typed_is_printed_as_given_with_its_position() {
        let at = Where::given(stripped("./some/layer")).at(position(1, 1));
        let diagnostic = Diagnostic::error(Code::YamlTag, Some(at), Message::new("tag"));
        assert_eq!(
            diagnostic.to_string(),
            "error [yaml-tag] ./some/layer:1:1: tag"
        );
    }

    #[test]
    fn a_position_counts_from_one() {
        assert_eq!(Position::new(0, 1), None);
        assert_eq!(Position::new(1, 0), None);
        assert_eq!(position(2, 5).to_string(), "2:5");
    }

    #[test]
    fn the_problems_of_a_source_not_there_yet_are_told_apart_in_order() {
        let problem =
            |text: &'static str| Diagnostic::error(Code::Source, None, Message::new(text));
        let (not_there, others) = Diagnostics::new()
            .with(problem("a").source_not_there_yet())
            .with(problem("b"))
            .with(problem("c").source_not_there_yet())
            .split_source_not_there_yet();
        assert_eq!(
            not_there
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            ["error [source] a", "error [source] c"]
        );
        assert_eq!(
            others.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["error [source] b"]
        );
    }

    #[test]
    fn every_code_prints_in_kebab_case() {
        let printed: Vec<&str> = [
            Code::Yaml,
            Code::YamlTag,
            Code::Layer,
            Code::Manifest,
            Code::NoManifest,
            Code::Lock,
            Code::Source,
        ]
        .map(Code::as_str)
        .to_vec();
        assert_eq!(
            printed,
            [
                "yaml",
                "yaml-tag",
                "layer",
                "manifest",
                "no-manifest",
                "lock",
                "source"
            ]
        );
    }

    #[test]
    fn a_message_joins_its_parts_in_order() {
        let message = Message::new("expected ")
            .then(7_u32)
            .then(" of ")
            .then(9_u64)
            .then(" in ")
            .then(Escaped::from_untrusted("a\"b\u{202e}"))
            .then(" and ")
            .then(stripped("x\u{1b}y"));
        assert_eq!(
            message.to_string(),
            "expected 7 of 9 in \"a\\\"b\\u{202E}\" and xy"
        );
    }

    #[test]
    fn a_literal_cannot_break_the_one_line_rule() {
        assert_eq!(Message::new("a\nb\u{1b}c").to_string(), "abc");
    }

    struct Name(&'static str);

    impl sealed::Sealed for Name {}

    impl Printable for Name {
        fn printable(&self) -> &str {
            self.0
        }
    }

    #[test]
    fn a_printable_value_goes_into_a_message_as_it_is() {
        let message = Message::new("target ").then(MessagePart::printable(&Name("claude")));
        assert_eq!(message.to_string(), "target claude");
    }

    #[test]
    fn a_note_prints_as_a_note_and_is_neither_an_error_nor_a_warning() {
        let note = Diagnostic::note(
            Code::Collision,
            Some(Where::repository_file(Stripped::from_untrusted("a\u{1b}b"))),
            "text".into(),
        );
        assert_eq!(note.to_string(), "note [collision] ab: text");
        let diagnostics = Diagnostics::new().with(note);
        assert!(!diagnostics.has_errors());
        assert_eq!(
            (diagnostics.error_count(), diagnostics.warning_count()),
            (0, 0)
        );
    }

    #[test]
    fn diagnostics_keep_their_order_and_count_by_level() {
        let diagnostics = Diagnostics::new()
            .with(Diagnostic::warning(Code::Lock, None, "first".into()))
            .with(Diagnostic::error(Code::Yaml, None, "second".into()))
            .merge(Diagnostics::new().with(Diagnostic::error(Code::Layer, None, "third".into())));
        assert!(diagnostics.has_errors());
        assert_eq!(diagnostics.error_count(), 2);
        assert_eq!(diagnostics.warning_count(), 1);
        assert_eq!(
            diagnostics.to_string(),
            "warning [lock] first\nerror [yaml] second\nerror [layer] third\n"
        );
        let levels: Vec<Level> = diagnostics.iter().map(Diagnostic::level).collect();
        assert_eq!(levels, [Level::Warning, Level::Error, Level::Error]);
    }

    #[test]
    fn warnings_alone_are_not_errors() {
        let diagnostics =
            Diagnostics::new().with(Diagnostic::warning(Code::Lock, None, "x".into()));
        assert!(!diagnostics.has_errors());
        assert_eq!(Diagnostics::new().to_string(), "");
    }

    /// Text drawn from every code point, and from the characters that matter to diagnostics.
    fn any_text() -> impl Strategy<Value = String> {
        proptest::prop_oneof![
            any::<String>(),
            "[a:\\[\\]'\"\\\\\u{e9}\u{200b}\u{202e}\u{2028}\u{1b}\r\n ]{0,12}"
        ]
    }

    fn any_where() -> impl Strategy<Value = Where> {
        (
            any_text(),
            any_text(),
            0..3_u8,
            proptest::option::of((1..=u32::MAX, 1..=u32::MAX)),
        )
            .prop_map(|(first, second, shape, position)| {
                let place = match shape {
                    0 => Where::layer_file(stripped(&first), stripped(&second)),
                    1 => Where::repository_file(stripped(&first)),
                    _ => Where::given(stripped(&first)),
                };
                position
                    .and_then(|(line, column)| Position::new(line, column))
                    .map_or(place.clone(), |position| place.at(position))
            })
    }

    fn any_message() -> impl Strategy<Value = Message> {
        (
            any_text(),
            any_text(),
            any_text(),
            any::<u64>(),
            any::<usize>(),
        )
            .prop_map(|(first, second, third, number, count)| {
                Message::new("problem with ")
                    .then(stripped(&first))
                    .then(" and ")
                    .then(QuotedKey::from_untrusted(&second))
                    .then(" and ")
                    .then(Escaped::from_untrusted(&third))
                    .then(": ")
                    .then(number)
                    .then(count)
            })
    }

    fn any_diagnostic() -> impl Strategy<Value = Diagnostic> {
        (
            any::<bool>(),
            0..7_u8,
            proptest::option::of(any_where()),
            any_message(),
        )
            .prop_map(|(is_error, code, at, message)| {
                let code = [
                    Code::Yaml,
                    Code::YamlTag,
                    Code::Layer,
                    Code::Manifest,
                    Code::NoManifest,
                    Code::Lock,
                    Code::Source,
                ]
                .get(usize::from(code))
                .copied()
                .unwrap_or(Code::Yaml);
                if is_error {
                    Diagnostic::error(code, at, message)
                } else {
                    Diagnostic::warning(code, at, message)
                }
            })
    }

    proptest! {
        #[test]
        fn a_rendered_diagnostic_holds_no_control_or_format_character_or_line_feed(
            diagnostic in any_diagnostic()
        ) {
            let line = diagnostic.to_string();
            // A line that stripping leaves as it is holds no control or format character.
            let restripped = Stripped::from_untrusted(&line);
            prop_assert_eq!(restripped.as_str(), line.as_str());
            prop_assert!(line.chars().all(|character| !character.is_control()));
            let line_breaks = ['\n', '\r', '\u{2028}', '\u{2029}'];
            prop_assert!(!line.contains(line_breaks));
        }

        #[test]
        fn a_rendered_diagnostic_starts_with_its_level_and_code(diagnostic in any_diagnostic()) {
            let line = diagnostic.to_string();
            let start = format!("{} [{}] ", diagnostic.level(), diagnostic.code());
            prop_assert!(line.starts_with(&start));
        }

        #[test]
        fn rendered_diagnostics_are_one_line_each(
            items in proptest::collection::vec(any_diagnostic(), 0..5)
        ) {
            let count = items.len();
            let text = items.into_iter().collect::<Diagnostics>().to_string();
            prop_assert_eq!(text.matches('\n').count(), count);
            prop_assert!(text.is_empty() || text.ends_with('\n'));
        }
    }
}
