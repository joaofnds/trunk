import { describe, expect, it } from "vitest";
import {
	proseOf,
	tooltipsIn,
} from "../../__tests__/helpers/tooltip/prose-tooltip.js";
import { proseTooltips } from "./prose-tooltips.js";

const LOGO =
	"trunk-asset://asset/?repo=%2Frepo&amp;rev=head&amp;path=docs%2Four%20logo.png";

describe(proseTooltips, () => {
	it("says where a link leads", () => {
		expect(tooltipsIn('<a href="docs/install.md">guide</a>')).toEqual([
			"docs/install.md",
		]);
	});

	it("says nothing for a link whose text is its address", () => {
		const link = '<a href="https://trunk.example">https://trunk.example</a>';

		expect(tooltipsIn(link)).toEqual([null]);
	});

	it("opens on the title the author gave the link", () => {
		const link = '<a href="notes.md" title="What changed">notes</a>';

		expect(tooltipsIn(link)).toEqual(["What changed\nnotes.md"]);
	});

	it("leaves no title for the browser to show beside it", () => {
		const prose = proseOf(
			'<a href="a.md" title="A">a</a><img src="b.png" title="B">',
		);

		expect(prose.querySelector("[title]")).toBeNull();
	});

	it("says nothing for a picture that did not change", () => {
		expect(tooltipsIn(`<img src="${LOGO}" alt="The logo">`)).toEqual([null]);
	});

	describe("on a changed picture", () => {
		it.each([
			["a removed one", "md-word-delete"],
			["an added one", "md-word-add"],
			["one of a removed row", "md-removed"],
			["one of an added row", "md-added"],
		])("says what %s shows and where it is", (_, mark) => {
			const picture = `<span class="${mark}"><img src="${LOGO}" alt="The logo"></span>`;

			expect(tooltipsIn(picture)).toEqual(["The logo\ndocs/our logo.png"]);
		});

		it("says the web address of one that is elsewhere", () => {
			const picture =
				'<ins class="md-word-add"><img src="https://img.example/a.svg" alt=""></ins>';

			expect(tooltipsIn(picture)).toEqual(["https://img.example/a.svg"]);
		});

		it("says what one with no address was to show", () => {
			const picture =
				'<ins class="md-word-add"><img src="" alt="The logo"></ins>';

			expect(tooltipsIn(picture)).toEqual(["The logo"]);
		});

		it("says it with the address of the link around it", () => {
			const badge = `<ins class="md-word-add"><a href="https://ci.example"><img src="${LOGO}" alt="Build"></a></ins>`;

			expect(tooltipsIn(badge)).toEqual([
				"Build\ndocs/our logo.png\nhttps://ci.example",
				null,
			]);
		});
	});
});
