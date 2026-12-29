import { render } from "@testing-library/svelte";
import FoldChevron from "../../../lib/ui/FoldChevron.svelte";

export function showChevron({ open }: { readonly open: boolean }): SVGElement {
	const { container } = render(FoldChevron, { props: { open } });

	return container.querySelector("svg") as SVGElement;
}
