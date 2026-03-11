use std::path::Path;
use std::{error::Error, time::Instant};

use generalls::tsp::{TspInstance, TspProblem};

fn main() -> Result<(), Box<dyn Error>> {
    let tsplib_dir = Path::new("data/tsp/tsplib");
    println!("path,size,duration");
    // Iterate over all .json TSP instances in the tsplib_dir directory
    for entry in std::fs::read_dir(tsplib_dir)? {
        let entry = entry?;
        let path = entry.path();
        if let Ok(instance) = TspInstance::from_file(&path) {
            if instance.n < 2000 {
                let start = Instant::now();
                TspProblem::from_file(&path)?;
                println!("{},{},{}", path.display(), instance.n, start.elapsed().as_secs_f32());
            }
        }
    }
    Ok(())
}
