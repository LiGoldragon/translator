//! Typed settings handed to each classic socket operation by its program.

use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Limits {
    pub frame_deadline: Duration,
    pub frame_capacity_bytes: usize,
    pub text_limits: TextLimits,
    pub worker_ceiling: usize,
    pub first_answer_deadline: Option<Duration>,
}

/// The number of nodes and the nesting depth available to one Datom decode.
#[derive(Clone, Copy)]
pub struct TextLimits {
    pub node_limit: usize,
    pub depth_limit: usize,
}
