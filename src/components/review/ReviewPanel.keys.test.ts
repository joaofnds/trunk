import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	cardSaying,
	focusedThread,
	LINES_AND_NOTE,
	press,
	pressOn,
} from "../../__tests__/helpers/review/review-panel-keys.js";
import {
	commitThread,
	currentFileThread,
	done,
	NEEDS_ME,
	ONE_ON_MAIN,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ commits: ONE_ON_MAIN, threads: LINES_AND_NOTE });
});

it("names the keys under the threads", async () => {
	await host.open();

	const legend = screen.getByRole("note", { name: "Keyboard shortcuts" });
	expect(legend.textContent?.replace(/\s/g, "")).toBe(
		"JKmove↵opencodeRreplyDdoneXdismissOreopen",
	);
});

describe("J and K", () => {
	it.each([
		{ keys: ["j"], at: "on the commit" },
		{ keys: ["j", "j"], at: "on the lines" },
		{ keys: ["j", "j", "k"], at: "on the commit" },
		{ keys: ["j", "j", "k", "k", "k"], at: "on the commit" },
	])("reach the thread $at with $keys", async ({ keys, at }) => {
		await host.open();

		await press(...keys);

		expect(focusedThread()).toHaveTextContent(at);
	});

	it("mark the thread they reach, so the user sees where the keys are", async () => {
		await host.open();

		await press("j");

		expect(focusedThread()).toHaveAttribute("data-cursor");
	});

	it("carry on from a thread the user clicked", async () => {
		await host.open();
		await fireEvent.pointerDown(screen.getByText("on the commit"));

		await press("j");

		expect(focusedThread()).toHaveTextContent("on the lines");
		expect(focusedThread()).toHaveAttribute("data-cursor");
	});
});

it("takes the cursor to a clicked thread without a mark, since the pointer shows it", async () => {
	await host.open();
	await press("j");

	await fireEvent.pointerDown(screen.getByText("on the lines"));

	expect(focusedThread()).toHaveTextContent("on the lines");
	expect(focusedThread()).not.toHaveAttribute("data-cursor");
});

describe("D, X and O", () => {
	it.each([
		{ key: "d", next: "done" },
		{ key: "x", next: "dismissed" },
	])("set the focused thread $next with $key", async ({ key, next }) => {
		await host.open();

		await press("j", key);

		expect(host.sent("set_thread_state")).toEqual([
			{ path: "/repo", id: "note", next },
		]);
	});

	it("set it once while the key is held", async () => {
		await host.open();
		await press("j", "d");

		await fireEvent.keyDown(window, { key: "d", repeat: true });

		expect(host.count("set_thread_state")).toBe(1);
	});

	it("set the thread whose button has the focus, not the one under the cursor", async () => {
		await host.open();
		await press("j");
		const control = within(cardSaying("on the lines")).getByRole("button", {
			name: "Mark done",
		});
		control.focus();

		await pressOn(control, "d");

		expect(host.sent("set_thread_state")).toEqual([
			{ path: "/repo", id: "line", next: "done" },
		]);
	});

	describe("on a finished thread", () => {
		beforeEach(async () => {
			host.holds({
				commits: ONE_ON_MAIN,
				threads: [done(commitThread("finished", "all done"))],
			});
			await host.open();
			await fireEvent.click(
				screen.getByRole("button", { name: "Expand commit" }),
			);
			await press("j");
		});

		it("reopen it with O", async () => {
			await press("o");

			expect(host.sent("set_thread_state")).toEqual([
				{ path: "/repo", id: "finished", next: "open" },
			]);
		});

		it("leave it alone with X, which it cannot take", async () => {
			await press("x");

			expect(host.commands).not.toContain("set_thread_state");
		});
	});
});

describe("a thread that leaves the view once the keys settle it", () => {
	const NOTES = ["first", "second", "third"].map((id) =>
		commitThread(id, `${id} note`),
	);

	async function openAndSettle(
		id: string,
		...keys: readonly string[]
	): Promise<void> {
		host.holds({ commits: ONE_ON_MAIN, threads: NOTES });
		await host.open({ threadFilter: NEEDS_ME });
		await press(...keys);
		host.holds({
			commits: ONE_ON_MAIN,
			threads: NOTES.map((note) => (note.id === id ? done(note) : note)),
		});
		await host.refresh();
	}

	it("hands the cursor to the thread that took its place", async () => {
		await openAndSettle("second", "j", "j");

		expect(focusedThread()).toHaveTextContent("third note");
	});

	it("lets J move on from there", async () => {
		await openAndSettle("first", "j");

		await press("j");

		expect(focusedThread()).toHaveTextContent("third note");
	});

	it("hands the cursor up when it was the last", async () => {
		await openAndSettle("third", "j", "j", "j");

		expect(focusedThread()).toHaveTextContent("second note");
	});
});

describe("Enter", () => {
	let jumps: string[];

	beforeEach(() => {
		jumps = [];
	});

	async function open(): Promise<void> {
		await host.open({ onjump: ({ id }) => jumps.push(id) });
	}

	it("opens the focused thread's code", async () => {
		await open();

		await press("j", "j", "Enter");

		expect(jumps).toEqual(["line"]);
	});

	it("opens the code of a thread on a file as it is now", async () => {
		host.holds({
			commits: [],
			threads: [currentFileThread("pinned", "on the file")],
		});
		await open();

		await press("j", "Enter");

		expect(jumps).toEqual(["pinned"]);
	});

	it("opens nothing for a note on the whole commit", async () => {
		await open();

		await press("j", "Enter");

		expect(jumps).toEqual([]);
	});

	it("opens the thread J reached from another thread's button", async () => {
		await open();
		await press("j");
		const control = within(cardSaying("on the commit")).getByRole("button", {
			name: "Mark done",
		});
		control.focus();
		await pressOn(control, "j");

		await press("Enter");

		expect(focusedThread()).toHaveFocus();
		expect(jumps).toEqual(["line"]);
	});

	it.each([
		{ role: "button", name: "Mark done" },
		{ role: "textbox", name: "Reply" },
	])("is left to the $name $role it was pressed in", async ({ role, name }) => {
		await open();
		await press("j", "j");
		const control = within(cardSaying("on the lines")).getByRole(role, {
			name,
		});
		control.focus();

		await pressOn(control, "Enter");

		expect(jumps).toEqual([]);
	});
});
