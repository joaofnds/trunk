const SAID = '[role="status"], [role="alert"], dialog[open] [role="option"]';

/** What the window says of itself, its toasts, bands and notices, and what an
 *  open list offers, for a wait that expired. A command the host answered with a
 *  failure leaves nothing outstanding, so only the window tells what became of
 *  it. */
export function describeWindow(): string {
	const said = Array.from(document.querySelectorAll<HTMLElement>(SAID))
		.map((element) => element.textContent?.replace(/\s+/g, " ").trim() ?? "")
		.filter((text) => text !== "");

	return said.length > 0
		? `the window says:\n${said.map((text) => `  ${text}`).join("\n")}`
		: "the window says nothing of a failure";
}
