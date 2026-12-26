import { render } from "@testing-library/svelte";
import type { StatusDotTone } from "../../../lib/ui/StatusDot.svelte";
import StatusDot from "../../../lib/ui/StatusDot.svelte";

export function showDot(tone: StatusDotTone): Element {
	const { container } = render(StatusDot, { props: { tone } });

	return container.firstElementChild as Element;
}
