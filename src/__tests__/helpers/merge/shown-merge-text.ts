import { render } from "@testing-library/svelte";
import MergeText from "../../../components/merge/MergeText.svelte";

export const text = " \t".repeat(10_000);

export function showLongToken() {
	const { container } = render(MergeText, {
		text,
		showInvisibles: true,
		trailingStart: text.length,
	});

	return {
		container,
		marks: () => container.querySelectorAll("[data-glyph]").length,
	};
}
