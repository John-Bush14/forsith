use std::io::Write;

use forsith_shared::escape;

pub trait Benchmark {
    fn bench(&mut self, id: &str, mut f: impl FnMut(), reporter: &Reporter) {
        self.bench_with_setup(id, || (), |()| f(), reporter);
    }

    fn bench_with_setup<T>(
        &mut self,
        id: &str,
        setup: impl FnMut() -> T,
        f: impl FnMut(T),
        reporter: &Reporter,
    );
}

mod wallclock;

pub struct Bencher {
    pub wallclock: wallclock::Wallclock,
    pub filter: Option<String>,
}

impl Bencher {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            wallclock: wallclock::Wallclock::new(),
            filter: std::env::args().nth(1),
        }
    }

    pub fn bench<F>(&mut self, name: &str, f: F)
    where
        F: FnMut(),
    {
        if let Some(filter) = &self.filter
            && !name.contains(filter)
        {
            return;
        }

        let reporter = Reporter(name.to_string());

        self.wallclock.bench(name, f, &reporter);
    }

    pub fn bench_with_setup<T, S, F>(&mut self, name: &str, setup: S, f: F)
    where
        S: FnMut() -> T,
        F: FnMut(T),
    {
        if let Some(filter) = &self.filter
            && !name.contains(filter)
        {
            return;
        }

        let reporter = Reporter(name.to_string());

        self.wallclock.bench_with_setup(name, setup, f, &reporter);
    }
}

pub struct Reporter(String);

impl Reporter {
    pub fn start(&self, msg: &str) {
        print!("{}", self.message(msg));
        std::io::stdout().flush().expect("Failed to flush stdout");
    }

    fn message(&self, msg: &str) -> String {
        format!("{}{}:{} {}", escape::GREEN, self.0, escape::RESET, msg)
    }

    pub fn update(&self, msg: &str) {
        print!("{}\r{}", escape::CLEAR_LINE, self.message(msg));
        std::io::stdout().flush().expect("Failed to flush stdout");
    }

    pub fn finish(&self, msg: &str) {
        self.update(&format!("\n\t\t{}\n", msg.replace("\n", "\n\t\t")));
    }
}
