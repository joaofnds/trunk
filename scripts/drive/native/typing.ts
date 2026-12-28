import type { Instance } from "../client.js";
import { check } from "../scenario.js";

const FIELD = { role: "textbox", name: "Summary" };

export async function editTheSummary(app: Instance): Promise<void> {
	await app.type(FIELD, "naïve fix");
	for (const _ of "fix") await app.key("ArrowLeft");
	await app.key("a");
	await app.key("Space");
	await holds(app, {
		text: "naïve a fix",
		what: "the keys type where the arrows put the caret",
	});

	await app.request({ op: "menu-bar", path: ["Edit", "Undo"] });
	await holds(app, {
		text: "naïve fix",
		what: "Edit > Undo takes back the last run of typing",
	});

	await app.key("Meta+a");
	await app.key("Meta+x");
	await holds(app, { text: "", what: "Cmd+A and Cmd+X cut the whole summary" });

	await app.request({ op: "set-clipboard", text: "pasted" });
	await app.key("Meta+v");
	await holds(app, {
		text: "pasted",
		what: "Cmd+V pastes from the instance's own clipboard",
	});

	await app.key("Tab");
	const focused = await app.evaluate("document.activeElement.ariaLabel");
	check(focused === "Description", {
		ok: "Tab goes from the summary to the description",
		failure: `Tab went to ${focused}`,
	});
}

/** The marks macOS rewrites in text as it is typed. */
const LEFT_AS_TYPED = `"x" 'y' -- --force end... `;

export async function keepTheSummaryAsTyped(app: Instance): Promise<void> {
	await app.click(FIELD);
	await app.key("Meta+a");
	for (const letter of LEFT_AS_TYPED) {
		await app.key(letter === " " ? "Space" : letter);
	}

	await holds(app, {
		text: LEFT_AS_TYPED,
		what: "macOS leaves quotes, dashes and dots as they are typed",
	});
}

async function holds(
	app: Instance,
	{ text, what }: { readonly text: string; readonly what: string },
): Promise<void> {
	const held = await app.evaluate(
		`document.querySelector('[aria-label="${FIELD.name}"]').value`,
	);

	check(held === text, {
		ok: what,
		failure: `${what}: the summary holds ${JSON.stringify(held)}, not ${JSON.stringify(text)}`,
	});
}
