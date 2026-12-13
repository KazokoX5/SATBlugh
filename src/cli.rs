use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
pub struct SATCli {     
    #[arg(long = "output" , short, global=true)]
    pub output_path: Option<PathBuf>,

    #[arg(long, short, global=true, default_value = "cdcl")]
    pub solver: SATCliSolvers,
    
    #[command(subcommand)]
    pub command: SATCliCommand
    
}

#[derive(Subcommand)]
pub enum SATCliCommand {
    Dimacs {
        input: PathBuf
    },

    Color {
        input: PathBuf,
        #[arg(long)]
        k: u32
    },

    Propositional {
        input: PathBuf,
    },

    Knapsack {
        input: PathBuf,
        #[arg(short = 'O', long)]
        optimize: bool
    }
    
}


#[derive(Clone, Copy, ValueEnum)]
pub enum SATCliSolvers {
    Dpll,
    Cdcl,
}