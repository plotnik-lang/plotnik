use std::path::{Path, PathBuf};

pub(crate) struct Snapshot {
    pub path: PathBuf,
    pub name: String,
    pub kind: SnapshotKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum FrontendMode {
    Ast,
    Trivia,
    Definitions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectionPolicy {
    Include,
    Omit,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum LintPolicy {
    Strict,
    Normal,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum SerdePolicy {
    Include,
    Omit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VmMode {
    Output,
    Inspection,
    ExecutionTrace,
    Trace,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum SnapshotKind {
    Frontend(FrontendMode),
    Binding {
        lints: LintPolicy,
    },
    Nfa {
        lints: LintPolicy,
    },
    Bytecode {
        inspection: InspectionPolicy,
        lints: LintPolicy,
    },
    Types {
        serde: SerdePolicy,
        lints: LintPolicy,
    },
    Matcher {
        lints: LintPolicy,
    },
    Vm {
        mode: VmMode,
        lints: LintPolicy,
    },
}

impl SnapshotKind {
    fn classify(dirs: &[&str]) -> Result<Self, String> {
        let lints = if dirs.contains(&"lints") {
            LintPolicy::Strict
        } else {
            LintPolicy::Normal
        };
        match dirs {
            ["02-parser", "trivia", ..] => Ok(Self::Frontend(FrontendMode::Trivia)),
            ["02-parser", ..] => Ok(Self::Frontend(FrontendMode::Ast)),
            ["03-analyze", ..] => Ok(Self::Frontend(FrontendMode::Definitions)),
            ["04-emit", "binding", ..] => Ok(Self::Binding { lints }),
            ["04-emit", "nfa", ..] => Ok(Self::Nfa { lints }),
            ["04-emit", "bytecode", ..] => Ok(Self::Bytecode {
                inspection: if dirs.contains(&"inspection") {
                    InspectionPolicy::Include
                } else {
                    InspectionPolicy::Omit
                },
                lints,
            }),
            ["04-emit", "types", ..] => Ok(Self::Types {
                serde: if dirs.contains(&"serde") {
                    SerdePolicy::Include
                } else {
                    SerdePolicy::Omit
                },
                lints,
            }),
            ["04-emit", "rust", "module", ..] => Ok(Self::Matcher { lints }),
            ["06-vm", ..] => Ok(Self::Vm {
                mode: if dirs.contains(&"execution_trace") {
                    VmMode::ExecutionTrace
                } else if dirs.contains(&"inspection") {
                    VmMode::Inspection
                } else if dirs.contains(&"trace") {
                    VmMode::Trace
                } else {
                    VmMode::Output
                },
                lints,
            }),
            _ => Err(format!("unknown snapshot directory `{}`", dirs.join("/"))),
        }
    }

    pub fn preserves_query_layout(self) -> bool {
        matches!(
            self,
            Self::Frontend(FrontendMode::Ast | FrontendMode::Trivia)
        )
    }

    pub fn strict_lints(self) -> bool {
        match self {
            Self::Frontend(_) => false,
            Self::Binding { lints }
            | Self::Nfa { lints }
            | Self::Bytecode { lints, .. }
            | Self::Types { lints, .. }
            | Self::Matcher { lints }
            | Self::Vm { lints, .. } => matches!(lints, LintPolicy::Strict),
        }
    }

    pub fn legal_sections(self) -> &'static [SectionKind] {
        use SectionKind::*;

        match self {
            Self::Frontend(FrontendMode::Ast) => &[Diagnostics, Ast],
            Self::Frontend(FrontendMode::Trivia) => &[Diagnostics, Cst],
            Self::Frontend(FrontendMode::Definitions) => &[Diagnostics, Definitions],
            Self::Binding { .. } => &[Diagnostics],
            Self::Nfa { .. } => &[Diagnostics, Nfa],
            Self::Bytecode { .. } => &[Diagnostics, Bytecode],
            Self::Types { .. } => &[Diagnostics, Rust],
            Self::Matcher { .. } => &[Diagnostics, Matcher],
            Self::Vm { mode, .. } => match mode {
                VmMode::Output => &[Diagnostics, Output],
                VmMode::Inspection => &[Diagnostics, Output, Inspection],
                VmMode::ExecutionTrace => &[Diagnostics, Output, ExecutionTrace],
                VmMode::Trace => &[Diagnostics, Output, Trace],
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum SnapshotMode {
    Check,
    AcceptAll,
}

impl SnapshotMode {
    pub fn from_env() -> Result<Self, String> {
        if env_switch("SHOT")? {
            Ok(Self::AcceptAll)
        } else {
            Ok(Self::Check)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SectionKind {
    Diagnostics,
    Cst,
    Ast,
    Definitions,
    Nfa,
    Bytecode,
    Rust,
    Matcher,
    Output,
    Inspection,
    ExecutionTrace,
    Trace,
}

impl SectionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Diagnostics => "diagnostics",
            Self::Cst => "cst",
            Self::Ast => "ast",
            Self::Definitions => "definitions",
            Self::Nfa => "nfa",
            Self::Bytecode => "bytecode",
            Self::Rust => "rust",
            Self::Matcher => "matcher",
            Self::Output => "output",
            Self::Inspection => "inspection",
            Self::ExecutionTrace => "execution_trace",
            Self::Trace => "trace",
        }
    }

    pub fn from_header(header: &str) -> Option<Self> {
        ALL_SECTION_KINDS
            .iter()
            .copied()
            .find(|kind| kind.as_str() == header)
    }
}

const ALL_SECTION_KINDS: &[SectionKind] = &[
    SectionKind::Diagnostics,
    SectionKind::Cst,
    SectionKind::Ast,
    SectionKind::Definitions,
    SectionKind::Nfa,
    SectionKind::Bytecode,
    SectionKind::Rust,
    SectionKind::Matcher,
    SectionKind::Output,
    SectionKind::Inspection,
    SectionKind::ExecutionTrace,
    SectionKind::Trace,
];

pub(crate) struct GeneratedSection {
    pub kind: SectionKind,
    pub body: String,
}

impl GeneratedSection {
    pub fn new(kind: SectionKind, body: impl Into<String>) -> Self {
        Self {
            kind,
            body: body.into(),
        }
    }
}

pub(crate) struct GeneratedOutput {
    sections: Vec<GeneratedSection>,
}

impl GeneratedOutput {
    pub fn validate(kind: SnapshotKind, sections: Vec<GeneratedSection>) -> Result<Self, String> {
        let legal = kind.legal_sections();
        let mut output: Vec<GeneratedSection> = Vec::with_capacity(sections.len());
        let mut last_position = None;
        for section in sections {
            let position = legal
                .iter()
                .position(|candidate| *candidate == section.kind)
                .ok_or_else(|| format!("generated illegal `{}` section", section.kind.as_str()))?;
            if let Some(existing) = output.iter_mut().find(|item| item.kind == section.kind) {
                if section.kind != SectionKind::Diagnostics {
                    return Err(format!(
                        "generated duplicate `{}` section",
                        section.kind.as_str()
                    ));
                }
                if !existing.body.ends_with('\n') {
                    existing.body.push('\n');
                }
                existing
                    .body
                    .push_str(section.body.trim_start_matches('\n'));
                continue;
            }
            if last_position.is_some_and(|last| position < last) {
                return Err(format!(
                    "generated `{}` section out of order",
                    section.kind.as_str()
                ));
            }
            last_position = Some(position);
            output.push(section);
        }
        Ok(Self { sections: output })
    }

    pub fn into_sections(self) -> Vec<GeneratedSection> {
        self.sections
    }
}

pub(crate) fn snapshot(root: &Path, relative: &str) -> Result<Snapshot, String> {
    let (directory, _) = relative
        .rsplit_once('/')
        .ok_or_else(|| format!("snapshot path has no stage: {relative}"))?;
    let dirs = directory.split('/').collect::<Vec<_>>();
    Ok(Snapshot {
        path: root.join(relative),
        name: relative
            .strip_suffix(".txt")
            .expect("snapshot files end in .txt")
            .to_owned(),
        kind: SnapshotKind::classify(&dirs)?,
    })
}

fn env_switch(name: &str) -> Result<bool, String> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => Ok(false),
        Err(error) => Err(format!("read `{name}`: {error}")),
        Ok(value) if matches!(value.as_str(), "1" | "true") => Ok(true),
        Ok(value) if matches!(value.as_str(), "0" | "false") => Ok(false),
        Ok(value) => Err(format!(
            "`{name}` must be one of 0, 1, false, or true; got `{value}`"
        )),
    }
}
