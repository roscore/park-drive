# Maintaining the Park Drive roster

Edit [park-drive.json](../data/cars/park-drive.json). Keep the v0.2 snapshot intact. IDs are stable result keys. Domestic and imported model families have separate ten-place rankings. Preserve the time window, count, rank, market and source in each record. Specials have only the special flag in place of sales fields.

- Use millimetres for measured geometry. Keep the wheelbase and overhang split consistent with total length. Convert diameter to outer-front radius where necessary. Pair unavailable measurements with explicit nulls and update the gap register and validation tests.
- Put drive, mass, front tyre width and rated output under performance. Include the source URL and output basis. Add an output URL when the output comes from a different source. Use a separate differential URL and state its scope. Keep unknown hardware null.
- Include 3–6 Korean-market swatches from the linked model listing. Name the actual finish and use six hex digits for the visual approximation.
- Profile stations are percentages of body length from the rear. Hood length is measured from the front. Nose height is a percentage of body height. Pillar controls trim width and wheel_cm sets visual outer tyre diameter. Specify both lamp patterns, lower intake, rails, spokes and wing. Inspect both sides of the car and its rear in the garage.
- Review new source domains before extending the privacy scan. Update tests and rerun the README checks. Inspect screenshots and follow the native corner trace when changing handling.
