//! DTS and TrueHD made into Dolby Digital 5.1 on the TV. The video is copied
//! untouched, and the TV's player reads the result from a server on this
//! device: HLS where the file has a keyframe index, else one stream that is
//! restarted to seek. The remuxer is Nuvio's (`c/`).

mod remux;
mod server;
mod source;

pub use remux::set_queue_budget_mib;
pub use server::{Converter, Stream};
