//! The commands of a new operation: its name, the numbers of its kind and its
//! tool, its source, and its page. Apart from `actions` for the 400-line law.
//!
//! Provenance: our own module, as `actions`.

use crate::operations::quick_params;
use crate::state::{CommandKind, ErrorScope, State};
use camcraft_app::commands::{CommandError, CreateOperation};

/// A new operation of `kind` with the tool `tool`, which the user chose or the document
/// proposed (`""` for a kind that mounts none).
pub(crate) fn add_operation_with(state: &mut State, kind: usize, tool: &str) {
    let tool = tool.to_owned();
    let label = camcraft_app::operation::KindInfo::ALL
        .get(kind)
        .map_or("Operation", |k| k.label);
    let Some(name) = state.next_operation_name(label) else {
        *state.status = format!("cannot add an operation: no free name for {label}");
        return;
    };
    let mut params = quick_params(kind);
    // #6882: the one seed chain and the one wire condition seed, through
    // the app's doors - MCP `add_operation` applies the same two, so both
    // doors give the same operation for the same request. (#535 / #2011:
    // a quick-add wire contour picks the first condition compatible with
    // its mounted wire tool, falling back to the first stated condition so
    // the command refuses with a helpful message if none match; M11.3,
    // #3475, #1531 and #890: each seed acts only on the kinds it speaks
    // to.)
    if let Some(t) = camcraft_app::model::find_by_name(&state.world, &tool)
        .and_then(|e| camcraft_app::model::tool_of(&state.world, &e))
    {
        camcraft_app::operation::seed_for_tool(&state.world, &mut params, &t);
    }
    camcraft_app::operation::seed_condition(&state.world, &tool, &mut params);
    // #8332: a turning kind takes the one part as its source, as MCP's does.
    let src = camcraft_app::operation::seed_source(&state.world, kind);
    state.pending.push_back(CommandKind::NewOperation {
        name: name.clone(),
        tool,
        src,
        params,
    });
    state.show_when_made(name);
}

impl State {
    /// Run the command that makes the operation `name`, or say why there is none.
    pub(crate) fn run_create_operation(&mut self, name: &str, made: Result<CreateOperation, CommandError>) {
        match made {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("operation {name} created");
                if let Some(advice) = camcraft_app::open_feeds::no_feed_advice(&self.world, name) {
                    *self.status = format!("operation {name} created - {advice}");
                }
            }
            Err(err) => self.refuse(ErrorScope::Operation, format!("operation not created: {err}")),
        }
    }
}
