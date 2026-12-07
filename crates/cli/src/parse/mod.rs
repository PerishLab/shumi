mod canon;
mod choice;
mod seat;

pub use canon::*;
pub use choice::*;
pub use seat::*;

use clap::{Args as Fields, Parser, Subcommand};
use plumb::skill::command::Deed;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "shumi",
    version = plumb::version!("SHUMI"),
    about = "Coordinate local decision inquiries and rulings"
)]
pub struct Invocation {
    #[command(flatten)]
    pub output: Output,
    #[command(flatten)]
    pub launch: Launch,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Fields)]
pub struct Output {
    #[arg(long, global = true)]
    pub home: Option<PathBuf>,
    #[arg(long, global = true)]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "Launch a peer in a background terminal window")]
    Spawn(Peer),
    #[command(about = "Show seat leases and pane liveness")]
    Status,
    #[command(about = "Read a seat's pane snapshot")]
    Inspect(Inspect),
    #[command(about = "Send a message to a confirmed session")]
    Wake(Wake),
    #[command(about = "Retire a seat and cancel outstanding inquiries")]
    Retire(Retire),
    #[command(subcommand, about = "Manage decision precedents")]
    Canon(Canon),
    #[command(about = "List pending inquiries")]
    Pending {
        #[arg(long)]
        triage: bool,
    },
    #[command(about = "Issue a canon or human ruling")]
    Decide(Decide),
    #[command(about = "List rulings and delivery outcomes")]
    Rulings(Rulings),
    #[command(about = "Supersede an existing ruling")]
    Override(Override),
    #[command(subcommand, about = "Manage Shumi skill installations")]
    Skill(Deed),
    #[command(about = "Confirm this peer's runtime session")]
    Checkin(Checkin),
    #[command(about = "Submit an inquiry to the steward")]
    Ask(Ask),
    #[command(about = "Read the latest rulings for this peer")]
    Receipt { inquiry: Option<u64> },
}

#[derive(Fields)]
pub struct Checkin {
    #[arg(long)]
    pub session: Option<String>,
}
