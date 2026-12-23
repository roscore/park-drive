# Park Drive data scope

The [release catalogue](data/cars/park-drive.json) retains the [v0.2 snapshot](data/cars/v0.2.json) and restores the two omitted domestic ranks from its accompanying sales notes. The original sales reconciliation is preserved below. The rankings and inherited regional drawings have not all been audited anew.

## Explicit gaps and conventions

- Grandeur GN7, domestic rank 2 with 73,132 sales, uses the 5,035 mm sedan and 970 / 1,170 mm overhangs from the Hyundai drawing. Its turn radius remains null.
- Ray TAM, rank 8 with 48,571 sales, has no verified radius or front / rear split. Both overhangs are null. The game divides the remainder after wheelbase equally. Both unknown locks use 34 degrees for gameplay only. The radius test reports each unknown separately.
- The Australian i30 Sedan N sheet supports the electronic front limited-slip differential. Model Y and Model 3 have family-level open-drive evidence predating the current revisions. The G20 source describes the standard open configuration conditionally. Those three exact trims remain unverified.
- Differential type and source are null for Sorento, Grandeur, Sportage, Carnival, Avante, Seltos, Sonata, Ray, Santa Fe, Tucson, E-Class, 5 Series, Dolphin, GLC, Sealion 7, X3 and X5. Their simulated axles are open. A centre lock or traction-control feature alone does not establish a wheel differential type.
- In performance, source_url covers drive, curb mass, front tyre width, power and torque unless output_url overrides the latter two. Carnival combines Korean 7-seat mass and drive data with the Singapore hybrid system rating. Grandeur uses engine-only output. The Avante N uses the DCT weight. Tesla uses the specified Korean RWD variants. Curb ranges use the lower listed weight, and multiple tyre choices use a listed front size. HP / PS figures are treated as metric horsepower at 0.73549875 kW, kgf·m as 9.80665 N·m. Mixed markets and rating conventions limit comparisons.
- All 107 paint entries have Korean-market name sources. Availability varies by year and trim. RGB values, two-tone simplifications, visual wheel sizes and body details are illustrative. No manufacturer paint calibration or precise body scan is claimed.
- Geometry references include carryovers. During this session the direct Tesla manual requests returned access-denied pages and the South African Tucson PDF returned an upstream 525. Their inherited geometry has been retained with original citations. The Tucson performance record uses CarExpert. Source checks validate structure and expected omissions offline, without polling publishers.

## Hyundai Avante N / Elantra N

The extra `avante-n` entry has its own game records and is featured on the winding course. The regular Avante keeps domestic rank 5 and its original sales total.

- Hyundai Korea's Avante N 27MY drawing (`spec_url`, page 1) labels the front and rear overhangs individually at 920 and 1,070 mm. It gives length, width and height of 4,710 × 1,825 × 1,415 mm and a 2,720 mm wheelbase.
- Hyundai Australia identifies the i30 Sedan N as the overseas Avante N / Elantra N in its announcement “Hyundai Motor turns up the heat with first images of i30 Sedan N”. Page 2 of the MY24 i30 Sedan N sheet (`radius_url`) matches all four dimensions and both tracks (1,584 and 1,579 mm) for this N sedan.
- The Australian sheet's steering table on page 1 gives an 11.7 m minimum turning **diameter**. Halving 11,700 mm gives the game's 5,850 mm radius. Hyundai labels the measurement “between kerbs / walls” without separate values. The simulator applies its usual outer-front-wheel convention.

## Sales reconciliation

- The Ministry of Trade, Industry and Resources, November 2026 automotive industry trends, release 172552, figure 1 on page 4, lists domestic and imported passenger cars together. Model Y leads that table with 90,497. Removing it produces domestic positions 1–9, including Sorento 88,596, Grandeur 73,132 and Santa Fe 38,371. The domestic-only CarPrism table dated December 1 also covers Tucson at rank 10. Its 34,656 total combines Hyundai IR figures and November sales.
- The same ministry figure confirms November alone for Tucson 8,857, Avante 8,396 and Sportage 7,464. Only the cumulative values enter the game.
- Imported ranks follow the December 2 DataFact aggregation of KAIDA member registrations, January–November 2026. It groups derivatives under each family. E-Class has 22,555 and 5 Series has 21,522. QDEX's November 2026 report corroborates those totals including AMG and M5. BYD placed fourth **by brand** with 23,093. Dolphin led BYD with 9,729 cumulative registrations and ranks fifth across imported families.
- Maeil Business, article 12224840, citing CarIsYou data from the Ministry of Land, reports 22,550 E-Class, 21,103 BMW 5 Series and 90,499 Model Y. Those supplied sedan figures are independently confirmed in that series. The game keeps one KAIDA series across all ten ranks. It does not average or combine registration systems.

## How to read the vehicle dimensions

The ranks refer to the Korean market. The specifications refer to representative production bodies, including overseas versions. They are not verified Korean homologation data for every trim. For example, Avante uses the CN7 Elantra, Sportage the long-wheelbase NQ5 and GLC the X254 300d. For Seltos the source lists 1,610–1,615 mm in height, and the game uses the lower configuration. Sportage uses Kia's 1,665 mm roof-rack drawing and the 11.4 m kerb circle published for a same-wheelbase 1.6T AWD. The Santa Fe HEV drawing and turning circle likewise come from two regional Hyundai documents. Source URLs are retained separately for review.

Auto-Data, Tesla, Hyundai UK and CarExpert turning circles are diameters. The game halves them, including Model Y's 12.13 m circle. Kia Carnival and BYD already report radii. The simulator uses these as outer-front-wheel radii, an approximation when tyre-edge conventions differ. It retains the original track and mirror allowances. Static neighboring bodies represent obstacle envelopes. No drawing is a guarantee of clearance.
