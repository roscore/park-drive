![Park Drive: same corner with FF / FR / AWD](docs/evidence/park-drive/corner.gif)

# 파크 드라이브 · Park Drive

▶ **바로 해 보기 / Play now:** 저장소 오른쪽 About 링크 (GitHub Pages)

**KO** 게임용 근사 물리예요. 실제 차량 주행·주차 성능을 보장하지 않아요.
**EN** Game approximation only; it does not predict how a real car drives or parks.

## 한국어

국내 판매 상위 국산·수입차 20대 + 아반떼 N으로 실제 같은 주차장과 와인딩 코스를 달려 보는 브라우저 게임이에요. 설치·계정·서버 없이 브라우저 안에서만 돌아가요.

1. **차고**: 21대 중 하나를 고르고 턴테이블을 돌려 보기. 차마다 SUV·세단·미니밴 실루엣과 실제 국내 판매 컬러(총 107개, 이름과 출처 포함)를 골라요. 로고·엠블럼은 넣지 않았어요.
2. **구동 느낌**: FF·FR·AWD와 차동기(오픈·e-LSD 등), 공차중량·출력·타이어 폭이 물리에 반영돼요. 타이어 슬립·하중 이동이 있어서 FF는 밀리고, FR은 가속하면 뒤가 돌고, AWD는 안정적이에요. 위 GIF는 같은 코너를 세 구동 방식으로 돈 비교예요.
3. **코스 15개**: 마트·아파트 지하·기계식 주차·골목 T자 등 12개 + 주차장법 규격 칸 2개(일반 2.5×5.0 m, 확장 2.6×5.2 m) + 아반떼 N S 와인딩. 민트색 칸 안에 완전히 세우면 클리어.
4. **조작**: 키보드(누르는 만큼 핸들, 떼면 복원), 게임패드, 폰은 핸들 + 가속/제동 페달 + D/R 기어. 시점은 추격·탑뷰·운전석, 조향 감도 슬라이더 1개.

확인 못 한 제원(일부 회전반경·차동기 형식 등)은 지어내지 않고 [UNVERIFIED.md](UNVERIFIED.md)에 "미확인"으로 적어 뒀어요.

## English

A Korean-language, offline browser driving game. Pick one of 21 cars, drag the garage turntable, choose a paint and course, then stop entirely inside the mint bay. The 12 original layouts are followed by two regulation-sized bays and an Avante N S-course.

[Desktop garage](docs/evidence/park-drive/desktop.png) · [Touch controls](docs/evidence/park-drive/mobile-parking.png) · [Corner comparison](docs/evidence/park-drive/corner.gif)

### Controls

| Action | Keyboard | Touch | Standard gamepad |
| --- | --- | --- | --- |
| Steer | Hold left or right, release to centre | Rotate rim or drag hub sideways | Left stick |
| Accelerate / brake | Up / down or space to brake | 가속 / 제동 | RT / LT |
| Forward / reverse | D / R at rest | D / R | A / B |
| Chase, top, cockpit | C | Camera button | Y |

Use the single garage steering slider to adjust sensitivity. Yellow guides predict the body edges at parking speed. A red contact stops motion. Release the pedal and change direction to back out. Local bests and attempts are scoped by car and stage. Result links encode scores in the fragment and are unauthenticated.

### Run and verify

Use stable Rust, the wasm32-unknown-unknown target, Trunk 0.22.2 and Python 3.12+. Run `trunk serve --release --public-url /` for local play. The release build serves under `/park-drive/`. The CSP post-build hook hashes Trunk's bootstrap. The bundle uses only local WASM, CSS and generated bindings. No backend or external runtime assets. Pushes to main of the public repository deploy to GitHub Pages after all checks pass.

```sh
rustup target add wasm32-unknown-unknown
python -m pip install playwright pillow
python -m playwright install chromium
bash tools/privacy_check.sh
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --test dynamics -- --nocapture
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
trunk build --release
python tools/browser_check.py
python tools/game_check.py --evidence
python tools/corner.py
```

The Playwright tests intercept local bundle requests in memory. Set `CHROMIUM_PATH` to reuse an installed Chromium executable. Pillow is used only to plot the native Rust telemetry. [All captures](docs/evidence/park-drive/) include both requested viewports.

### Handling and data

Each animation frame samples input for a 120 Hz solver. Four contact patches use individual Ackermann angles, axle and side load transfer, a saturating brush approximation, a friction circle and driven-axle torque limits. A clutch bias redirects torque from the unloaded wheel. Walking speed blends into exact rear-axle arcs. Parking is governed at 1.8 m/s. Stage 15 permits 36 m/s and ends in a stopping box.

The [corner test](tests/dynamics.rs) holds the Avante N chassis constant and changes the drive layout with open differentials, 16 m/s entry speed, full throttle and 11.2% left lock. At 1.5 seconds the expected yaw rates in rad/s are FF 0.09–0.14, AWD 0.20–0.28 and FR 0.80–1.05. This deliberate stress test can spin the rear-drive car. The GIF shows signed forward speed. Static load splits, CG height, gearing, steering pull, wheel spin, friction and suspension response are game approximations. The model omits detailed power curves, electronic stability control and road elevation.

The [catalogue](data/cars/park-drive.json) retains the January–November 2026 domestic sales and import registration lineage, plus an unranked Avante N. It pairs representative bodies with Korean-market paint names. [Scope and gaps](UNVERIFIED.md) cover the missing steering and differential data. [Stage definitions](src/game.rs) cite the Korean Parking Lot Act Enforcement Rule, articles 3 and 6, for the 2.5 × 5.0 m and 2.6 × 5.2 m bays and 6 m perpendicular aisle. Other course details are game design choices. Use the game for entertainment only.

[MIT license](LICENSE) · park-drive contributors
