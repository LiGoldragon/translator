//! Bootstrap choice for programs using the classic sockets, not a library fallback.

use crate::{Limits, TextLimits};
use signal::{MAXIMUM_SIGNAL_BYTES, MAXIMUM_SIGNAL_DEPTH};
use std::time::Duration;

pub const CLASSIC_STOCK_LIMITS: Limits = Limits {
    frame_deadline: Duration::from_secs(120),
    frame_capacity_bytes: MAXIMUM_SIGNAL_BYTES,
    text_limits: TextLimits {
        node_limit: MAXIMUM_SIGNAL_BYTES,
        depth_limit: MAXIMUM_SIGNAL_DEPTH,
    },
    worker_ceiling: 128,
    first_answer_deadline: None,
};
