import { textOf } from "../../../src/__tests__/helpers/shown-text.js";

const SAID =
	'[role="status"], [role="alert"], [role="log"] > *, dialog[open] [role="option"]';

export function describeWindow(): string {
	const said = Array.from(document.querySelectorAll<HTMLElement>(SAID))
		.map((element) => textOf(element))
		.filter((text) => text !== "");

	return said.length > 0
		? `the window says:\n${said.map((text) => `  ${text}`).join("\n")}`
		: "the window says nothing of a failure";
}
