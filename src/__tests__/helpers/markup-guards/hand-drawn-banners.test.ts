import { describe, expect, it } from "vitest";
import { handDrawnBanners } from "./hand-drawn-banners.js";

describe(handDrawnBanners, () => {
	it.each([
		[
			'<div class="px-3 bg-banner-warning-bg">Merging</div>',
			["banner-warning-bg at line 1"],
		],
		[
			'<div\n\tstyle:background="var(--color-banner-info-bg)"\n>Reverting</div>',
			["banner-info-bg at line 2"],
		],
		[
			"<style>\n.strip {\n\tcolor: var(--color-banner-info-border);\n}\n</style>",
			["banner-info-border at line 3"],
		],
	])("finds the banner color painted in %s", (source, offences) => {
		expect(handDrawnBanners(source)).toEqual(offences);
	});

	it.each([
		'<Banner tone="warning">Merging</Banner>',
		'<div data-testid="operation-banner">Merging</div>',
		"<!-- once bg-banner-warning-bg -->",
	])("leaves %s", (source) => {
		expect(handDrawnBanners(source)).toEqual([]);
	});
});
