//! Standalone Animation Studio surface used on mobile and desktop.
//!
//! This is Rustudio's native animation editor, not Roblox's bundled plugin.
//! It already owns keyframe editing, rig preview, KeyframeSequence
//! serialization and Roblox publishing. The facade gives app shells a stable
//! module name while the implementation remains organized under `anim_editor`.

pub use crate::anim_editor::*;
pub use crate::anim_editor::publish;
pub use crate::anim_editor::serialization;
pub use crate::anim_editor::state::AnimationEditor;
