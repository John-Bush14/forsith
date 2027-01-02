use forsith_shared::{interner::StringInterner, rng::{Rng, SimpleRng}};

const SIZES: [(&str, usize); 3] = [("small", 100), ("medium", 1_000), ("large", 10_000)];

fn main() {
    let mut b = forsith_bench::Bencher::new();

    for (name, n) in SIZES {
        b.wallclock.throughput = Some((n, String::from("Interns")));

        b.bench_with_setup(
            format!("interner::intern_new_string_{name}").as_str(),
            || {
                (
                    StringInterner::new(),
                    (0..n).map(|i| i.to_string()).collect::<Vec<String>>(),
                )
            },
            |(mut interner, strs)| {
                for str in strs {
                    std::hint::black_box(interner.interned(&str));
                }
            },
        );

        b.bench_with_setup(
            format!("interner::intern_existing_string_{name}").as_str(),
            || {
                let mut interner = StringInterner::new();

                for i in 0..n {
                    interner.interned(&i.to_string());
                }

                let strs = (0..n).map(|_| ((<SimpleRng as Rng<f64>>::random() * n as f64) as u64).to_string()).collect::<Vec<String>>();

                (interner, strs)
            },
            |(mut interner, strs)| {
                for str in strs {
                    std::hint::black_box(interner.interned(&str));
                }
            },
        )
    }
}
