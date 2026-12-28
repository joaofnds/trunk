import { waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	drawTall,
	standAt,
	TooltipPage,
} from "../../__tests__/helpers/hovered-tooltip.js";
import { drawTextAt, layOutText } from "../../__tests__/helpers/text-layout.js";
import { SHOW_DELAY_MS } from "./tooltip.js";
import { trackTooltips } from "./tooltips.js";

describe(trackTooltips, () => {
	let page: TooltipPage;
	beforeEach(() => {
		page = TooltipPage.untilTestEnds();
	});
	afterEach(() => {
		vi.restoreAllMocks();
		document.body.replaceChildren();
	});

	it("shows the text of the element the pointer rests on", () => {
		page.hover(page.put("Stash"));

		expect(page.text).toBe("Stash");
	});

	it("shows nothing before the pointer has rested", () => {
		page.enter(page.put("Stash"));
		page.rest(SHOW_DELAY_MS - 1);

		expect(page.tooltip).toBeNull();
	});

	it("shows nothing when the pointer leaves before it has rested", () => {
		const button = page.put("Stash");

		page.enter(button);
		page.leave(button);
		page.rest();

		expect(page.tooltip).toBeNull();
	});

	it("hides when the pointer leaves", () => {
		const button = page.put("Stash");
		page.hover(button);

		page.leave(button);

		expect(page.tooltip).toBeNull();
	});

	it("shows only the inner of two nested elements that carry a text", () => {
		const row = page.put("A row");
		const mark = row.appendChild(page.put("A mark in it"));
		page.hover(row);

		page.enter(mark, row);
		page.rest();

		expect(page.texts).toEqual(["A mark in it"]);
	});

	it("shows the outer one's text when the pointer goes back from the inner", () => {
		const row = page.put("A row");
		const mark = row.appendChild(page.put("A mark in it"));
		page.hover(mark);

		page.leave(mark, row);
		page.enter(row, mark);
		page.rest();

		expect(page.texts).toEqual(["A row"]);
	});

	it("stays hidden after a click while the pointer moves within its element", () => {
		const button = page.put("Stash");
		const icon = button.appendChild(document.createElement("i"));
		page.hover(button);
		button.click();

		page.enter(icon, button);
		page.rest();

		expect(page.tooltip).toBeNull();
	});

	it("shows the text of the focused element", () => {
		page.focus(page.put("Stash"));

		expect(page.text).toBe("Stash");
	});

	it("shows nothing over a field that takes the focus to be typed in", () => {
		const field = document.createElement("textarea");
		field.dataset.tooltip = "Write a reply (R)";
		document.body.appendChild(field);

		page.focus(field);
		expect(page.tooltip).toBeNull();

		page.hover(field);
		expect(page.text).toBe("Write a reply (R)");
	});

	it("hides when the focus leaves", () => {
		const button = page.put("Stash");
		page.focus(button);

		button.blur();

		expect(page.tooltip).toBeNull();
	});

	it("hides when a dialog opened over its element takes the focus", () => {
		page.hover(page.put("Stash"));

		page.openDialog().focus();

		expect(page.tooltip).toBeNull();
	});

	it("shows nothing when a dialog takes the focus before the pointer has rested", () => {
		page.enter(page.put("Stash"));

		page.openDialog().focus();
		page.rest();

		expect(page.tooltip).toBeNull();
	});

	it("stays over an element of the dialog that holds the focus", () => {
		const field = page.openDialog();
		const button = page.put("Close");
		field.before(button);
		page.hover(button);

		field.focus();

		expect(page.text).toBe("Close");
	});

	it("hides when its element is clicked", () => {
		const button = page.put("Stash");
		page.hover(button);

		button.click();

		expect(page.tooltip).toBeNull();
	});

	it("hides as its element is pressed, and stays hidden through a drag", () => {
		const push = page.put("Push");
		page.hover(push);

		page.pressMouse(push);
		page.rest();

		expect(page.tooltip).toBeNull();
	});

	it("describes its control to a screen reader while it shows", () => {
		const push = page.put("Copy SHA");
		push.textContent = "3f2a91c";

		page.focus(push);

		expect(push).toHaveAccessibleName("3f2a91c");
		expect(push).toHaveAccessibleDescription("Copy SHA");
	});

	it("keeps the description its control already has", () => {
		const push = page.put("Push");
		const reason = document.createElement("p");
		reason.id = "reason";
		reason.textContent = "No remote";
		document.body.appendChild(reason);
		push.setAttribute("aria-describedby", "reason");
		page.focus(push);
		expect(push).toHaveAccessibleDescription("No remote Push");

		push.blur();

		expect(push).toHaveAccessibleDescription("No remote");
	});

	it("leaves a control it only names again without a description", () => {
		const push = page.put("Push");
		push.setAttribute("aria-label", "Push");

		page.focus(push);

		expect(page.text).toBe("Push");
		expect(push).not.toHaveAttribute("aria-describedby");
	});

	it("reads a reason its control already gives only once", () => {
		const push = page.put("No remote");
		const reason = document.createElement("p");
		reason.id = "reason";
		reason.textContent = "No remote";
		document.body.appendChild(reason);
		push.setAttribute("aria-describedby", "reason");

		page.focus(push);

		expect(push).toHaveAccessibleDescription("No remote");
	});

	it("shows again when the pointer comes back after a click", () => {
		const button = page.put("Stash");
		page.hover(button);
		button.click();

		page.hover(button);

		expect(page.text).toBe("Stash");
	});

	it("shows one tooltip for an element both pointed at and focused", () => {
		const button = page.put("Stash");

		page.hover(button);
		page.focus(button);

		expect(page.texts).toEqual(["Stash"]);
	});

	it("hides when its element leaves the page", async () => {
		const button = page.put("Stash");
		page.hover(button);

		button.remove();

		await waitFor(() => expect(page.tooltip).toBeNull());
	});

	it("shows nothing for an element that left the page before the pointer had rested", () => {
		const button = page.put("Stash");

		page.enter(button);
		button.remove();
		page.rest();

		expect(page.tooltip).toBeNull();
	});

	it("shows nothing once the page stops tracking", () => {
		const button = page.put("Stash");
		page.hover(button);

		page.stop();
		page.hover(button);

		expect(page.tooltip).toBeNull();
	});

	it("shows an element that asks for it at once as the pointer enters", () => {
		page.enter(page.put("Ana Lima", "at-once"));
		page.rest(0);

		expect(page.text).toBe("Ana Lima");
	});

	describe("when the text changes", () => {
		it("shows the text the element carries by then", () => {
			const button = page.put("Stash");

			page.enter(button);
			button.dataset.tooltip = "Pop";
			page.rest();

			expect(page.text).toBe("Pop");
		});

		it("follows it while it shows", async () => {
			const button = page.put("Pull");
			page.hover(button);

			button.dataset.tooltip = "Pulling…";

			await waitFor(() => expect(page.text).toBe("Pulling…"));
		});

		it("shows a text that arrives while the pointer rests on an empty cell", async () => {
			const cell = page.put("");
			page.hover(cell);

			cell.dataset.tooltip = "+1 −0, 1 file changed";

			await waitFor(() => expect(page.text).toBe("+1 −0, 1 file changed"));
		});

		it("hides once the text is blank", async () => {
			const button = page.put("Stash");
			page.hover(button);

			button.dataset.tooltip = "";

			await waitFor(() => expect(page.tooltip).toBeNull());
		});

		it("breaks the lines of a report only while it has some", async () => {
			const button = page.put("Pull\nbackup: fetch failed");
			page.hover(button);
			expect(page.tooltip).toHaveClass("tooltip-pop-multiline");

			button.dataset.tooltip = "Pull";

			await waitFor(() =>
				expect(page.tooltip).not.toHaveClass("tooltip-pop-multiline"),
			);
		});
	});

	it("shows nothing for a blank text", () => {
		page.hover(page.put("   "));

		expect(page.tooltip).toBeNull();
	});

	describe("where its element stands", () => {
		it("follows it as a pane scrolls", () => {
			const button = page.put("Stash");
			const list = page.hold(button, "visible");
			standAt(button, new DOMRect(20, 100, 24, 24));
			page.focus(button);
			expect(page.tooltip).toHaveStyle({ top: "130px" });

			standAt(button, new DOMRect(20, 60, 24, 24));
			list.dispatchEvent(new Event("scroll"));

			expect(page.tooltip).toHaveStyle({ top: "90px" });
		});

		it("hides when a pane scrolls it out of view", () => {
			const button = page.put("Stash");
			const list = page.hold(button, "auto");
			standAt(list, new DOMRect(0, 0, 200, 50));
			standAt(button, new DOMRect(20, 10, 24, 24));
			page.focus(button);

			standAt(button, new DOMRect(20, 60, 24, 24));
			list.dispatchEvent(new Event("scroll"));

			expect(page.tooltip).toBeNull();
		});

		it("opens above it at the bottom of the window", () => {
			drawTall(24);
			const button = page.put("Stash");
			standAt(button, new DOMRect(100, window.innerHeight - 28, 80, 28));

			page.hover(button);

			expect(page.tooltip).toHaveStyle({
				top: `${window.innerHeight - 58}px`,
			});
		});

		it("moves below it when a resize makes the room", () => {
			drawTall(24);
			const button = page.put("Stash");
			standAt(button, new DOMRect(100, window.innerHeight - 28, 80, 28));
			page.hover(button);

			standAt(button, new DOMRect(100, 10, 80, 28));
			window.dispatchEvent(new Event("resize"));

			expect(page.tooltip).toHaveStyle({ top: "44px" });
		});
	});

	describe("when the text is taller than the window", () => {
		let button: HTMLButtonElement;
		beforeEach(() => {
			drawTall(window.innerHeight * 2);
			button = page.put("a long report");
		});

		it("keeps the report inside the window", () => {
			page.hover(button);

			expect(page.tooltip).toHaveClass("tooltip-pop-scrollable");
			const { top, maxHeight } = page.tooltip?.style ?? {};
			expect(
				Number.parseFloat(top ?? "") + Number.parseFloat(maxHeight ?? ""),
			).toBeLessThanOrEqual(window.innerHeight);
		});

		it("stays while the pointer moves into it to scroll", () => {
			page.hover(button);
			const report = page.tooltip as HTMLElement;

			page.leave(button, report);
			report.dispatchEvent(new Event("scroll"));

			expect(page.tooltip).toBe(report);
		});

		it("hides when the pointer leaves it", () => {
			page.hover(button);
			const report = page.tooltip as HTMLElement;
			page.leave(button, report);

			page.leave(report);

			expect(page.tooltip).toBeNull();
		});

		it("pages with the keys while its button has the focus", () => {
			page.focus(button);
			const report = page.tooltip as HTMLElement;
			Object.defineProperty(report, "clientHeight", { value: 120 });

			const pages = ["PageDown", "PageDown", "PageUp"].map((key) => {
				page.press(button, key);
				return report.scrollTop;
			});

			expect(pages).toEqual([120, 240, 120]);
		});

		it("keeps the keys it reads from the page", () => {
			page.focus(button);

			expect(page.press(button, "PageDown").defaultPrevented).toBe(true);
		});

		it("hides on Escape and leaves the focus where it is", () => {
			page.focus(button);

			page.press(button, "Escape");

			expect(page.tooltip).toBeNull();
			expect(button).toHaveFocus();
		});

		it("leaves the keys to the page once it is gone", () => {
			page.focus(button);
			page.press(button, "Escape");

			expect(page.press(button, "PageDown").defaultPrevented).toBe(false);
		});
	});

	describe("for an element that asks for it when its text is cut", () => {
		const summary = "feat: a summary too long for its column";
		let cell: HTMLElement;
		beforeEach(() => {
			cell = page.put(summary, "when-cut");
			cell.textContent = summary;
		});

		it("shows the whole text while its box cuts it", () => {
			layOutText(cell, 300, 120);

			page.hover(cell);

			expect(page.text).toBe(summary);
		});

		it("shows nothing while the text fits", () => {
			layOutText(cell, 120, 120);

			page.hover(cell);

			expect(page.tooltip).toBeNull();
		});

		// A flex column's box is often a fraction of a pixel wide, and the text
		// fits it with no ellipsis drawn.
		it("shows nothing when the box is a fraction wider than clientWidth says", () => {
			layOutText(cell, 150.3, 150.4);

			page.hover(cell);

			expect(page.tooltip).toBeNull();
		});

		it("shows the whole text while its box has no room for the last line", () => {
			layOutText(cell, 120, 120);
			drawTextAt([
				{ left: 0, right: 120, top: 0, bottom: 15 },
				{ left: 0, right: 80, top: 14, bottom: 31 },
			]);

			page.hover(cell);

			expect(page.text).toBe(summary);
		});

		describe("with a part that cuts its own text", () => {
			let part: HTMLElement;
			beforeEach(() => {
				layOutText(cell, 300, 400);
				part = cell.appendChild(document.createElement("span"));
				part.style.overflow = "hidden";
			});

			it("shows the whole text while the part cuts it", () => {
				part.getBoundingClientRect = () => new DOMRect(0, 0, 120, 15);

				page.hover(cell);

				expect(page.text).toBe(summary);
			});

			it("shows the whole text while the part has fallen out of the line", () => {
				drawTextAt([new DOMRect(0, 23, 300, 15)]);

				page.hover(cell);

				expect(page.text).toBe(summary);
			});

			it("shows nothing while the part fits beside the rest", () => {
				part.getBoundingClientRect = () => new DOMRect(0, 0, 300, 15);

				page.hover(cell);

				expect(page.tooltip).toBeNull();
			});
		});

		it("hides when a resize makes the text fit", () => {
			layOutText(cell, 300, 120);
			page.hover(cell);

			layOutText(cell, 300, 360);
			window.dispatchEvent(new Event("resize"));

			expect(page.tooltip).toBeNull();
		});

		it("comes back when a resize cuts the text again", () => {
			layOutText(cell, 300, 360);
			page.hover(cell);

			layOutText(cell, 300, 120);
			window.dispatchEvent(new Event("resize"));

			expect(page.text).toBe(summary);
		});
	});
});
