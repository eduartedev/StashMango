// Scripts de git-flow (AVH Edition), vendored from
// https://github.com/petervanderdoes/gitflow-avh (rama develop).
// Se instalan en ~/.stashmango/gitflow y git los encuentra vía PATH.

pub const FILES: &[(&str, &str)] = &[
    ("git-flow", include_str!("../gitflow-scripts/git-flow")),
    ("git-flow-bugfix", include_str!("../gitflow-scripts/git-flow-bugfix")),
    ("git-flow-config", include_str!("../gitflow-scripts/git-flow-config")),
    ("git-flow-feature", include_str!("../gitflow-scripts/git-flow-feature")),
    ("git-flow-hotfix", include_str!("../gitflow-scripts/git-flow-hotfix")),
    ("git-flow-init", include_str!("../gitflow-scripts/git-flow-init")),
    ("git-flow-log", include_str!("../gitflow-scripts/git-flow-log")),
    ("git-flow-release", include_str!("../gitflow-scripts/git-flow-release")),
    ("git-flow-support", include_str!("../gitflow-scripts/git-flow-support")),
    ("git-flow-version", include_str!("../gitflow-scripts/git-flow-version")),
    ("gitflow-common", include_str!("../gitflow-scripts/gitflow-common")),
    ("gitflow-shFlags", include_str!("../gitflow-scripts/gitflow-shFlags")),
    ("LICENSE", include_str!("../gitflow-scripts/LICENSE")),
];
