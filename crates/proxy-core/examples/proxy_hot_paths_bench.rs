use std::hint::black_box;
use std::time::Instant;

fn bench<F: FnMut()>(name: &str, iters: u32, mut f: F) {
    for _ in 0..2 {
        f();
    }
    let mut best = f64::MAX;
    for _ in 0..7 {
        let start = Instant::now();
        for _ in 0..iters {
            f();
        }
        let ns = start.elapsed().as_nanos() as f64 / f64::from(iters);
        if ns < best {
            best = ns;
        }
    }
    println!("{name}\t{best:.1}");
}

fn main() {
    let regions = [
        "日本",
        "美国",
        "新加坡",
        "香港",
        "德国",
        "英国",
        "巴西",
        "法国",
        "荷兰",
        "台湾",
    ];
    let lines: Vec<String> = (0..500usize)
        .map(|i| {
            let region = regions[i % regions.len()];
            match i % 3 {
                0 => format!(
                    "vless://00000000-0000-0000-0000-{i:012}@node{i}.example.com:443?security=tls&type=ws&path=%2Fws&host=edge{i}.example.com&sni=edge{i}.example.com#%F0%9F%87%AF%F0%9F%87%B5-{region}-{i}"
                ),
                1 => format!(
                    "vless://00000000-0000-0000-0000-{i:012}@node{i}.example.com:443?security=reality&type=tcp&sni=www.example.com&fp=chrome&pbk=abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890&sid=0123456789abcdef&flow=xtls-rprx-vision#{region}-reality-{i}"
                ),
                _ => format!(
                    "hysteria2://secret-password-{i}@edge{i}.example.net:8443?sni=edge{i}.example.net&obfs=salamander&obfs-password=obfs-{i}&mport=20000-30000#{region}-hy2-{i}"
                ),
            }
        })
        .collect();
    let plain = lines.join("\n");
    let encoded =
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, plain.as_bytes());
    let parsed = proxy_core::parse_subscription(plain.as_bytes()).expect("benchmark subscription");

    bench("proxy/parse_subscription_plain_500", 300, || {
        black_box(proxy_core::parse_subscription(black_box(plain.as_bytes())).unwrap());
    });
    bench("proxy/parse_subscription_base64_500", 300, || {
        black_box(proxy_core::parse_subscription(black_box(encoded.as_bytes())).unwrap());
    });
    bench("proxy/parse_node_connection_config_500", 300, || {
        for node in &parsed.candidates {
            black_box(proxy_core::parse_node_connection_config(black_box(node)).ok());
        }
    });
    let names: Vec<String> = parsed
        .candidates
        .iter()
        .map(|node| node.name.clone())
        .collect();
    bench("proxy/classify_region_500", 1000, || {
        for name in &names {
            black_box(proxy_core::classify_region(black_box(name)));
        }
    });
}
