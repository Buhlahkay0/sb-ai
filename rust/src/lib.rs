pub mod abilities;
pub mod actions;
pub mod belief;
pub mod cards;
pub mod deck_guess;
pub mod depth;
pub mod draw;
pub mod effects;
pub mod events;
pub mod frontline;
pub mod ismcts;
pub mod json;
pub mod playouts;
pub mod rng;
pub mod rules;
pub mod shared_tree;
pub mod state;

/// Every program here uses mimalloc, because the Mac's own allocator makes threads wait on each other
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
