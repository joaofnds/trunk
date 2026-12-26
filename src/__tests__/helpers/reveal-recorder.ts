import { replaceUntilTestEnds } from "./replace-until-test-ends.js";

export function recordReveals(
	onreveal: () => void = () => {},
): readonly Element[] {
	const revealed: Element[] = [];
	replaceUntilTestEnds(
		Element.prototype,
		"scrollIntoView",
		function (this: Element) {
			revealed.push(this);
			onreveal();
		},
	);

	return revealed;
}
