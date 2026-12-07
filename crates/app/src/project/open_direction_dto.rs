//! The file mirror of `operation::OpenDirection` (#5606): travel direction law
//! for unset (centerline) open DXF sketch chains in `2D Contour`.
//! Provenance: our own project-file format; no vendor material consulted.

use serde::{Deserialize, Serialize};

use crate::operation::OpenDirection;

/// `climb` is the legacy default and is skipped on save so every file without
/// `open_direction: "drawn"` stays byte-exact at its existing project version.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OpenDirectionDto {
    #[default]
    Climb,
    Drawn,
}

impl OpenDirectionDto {
    /// The serde skip test: the legacy default stays off the wire.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::Climb
    }
}

impl From<OpenDirection> for OpenDirectionDto {
    fn from(d: OpenDirection) -> Self {
        match d {
            OpenDirection::Climb => Self::Climb,
            OpenDirection::Drawn => Self::Drawn,
        }
    }
}

impl From<OpenDirectionDto> for OpenDirection {
    fn from(d: OpenDirectionDto) -> Self {
        match d {
            OpenDirectionDto::Climb => Self::Climb,
            OpenDirectionDto::Drawn => Self::Drawn,
        }
    }
}
