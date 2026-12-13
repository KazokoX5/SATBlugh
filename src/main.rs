use clap::Parser;

use crate::cli::{SATCli, SATCliCommand};

// mod types;
mod cli;



fn main() {
    match SATCli::parse().command {
        SATCliCommand::Color { input, k } => println!("Color Problem {}, k={}", input.display(), k),
        SATCliCommand::Dimacs { input } => println!("DIMACS Problem {}", input.display()),
        SATCliCommand::Knapsack { input, optimize } => println!("Knapsack {}, optimize = {}", input.display(), optimize),
        SATCliCommand::Propositional { input } => println!("Propositional Problem {}", input.display())
     }
}
