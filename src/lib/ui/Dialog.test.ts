import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import Dialog from "./Dialog.svelte";

const body = createRawSnippet(() => ({ render: () => "<p>Body</p>" }));
const actions = createRawSnippet(() => ({
	render: () => "<button>Create</button>",
}));

describe("Dialog", () => {
	it("is open as a modal named by its title from the moment it mounts", () => {
		render(Dialog, { props: { title: "Create Branch", children: body } });

		expect(
			screen.getByRole("dialog", { name: "Create Branch" }),
		).toHaveAttribute("open");
	});

	it("draws the raised surface in the one radius with the deep shadow", () => {
		render(Dialog, { props: { title: "Create Branch", children: body } });

		expect(screen.getByRole("dialog")).toHaveClass(
			"bg-surface-raised",
			"border-border",
			"rounded",
			"shadow-lg",
		);
	});

	it("stays centred where the reset would pin it to the corner", () => {
		render(Dialog, { props: { title: "Create Branch", children: body } });

		expect(screen.getByRole("dialog")).toHaveClass(
			"fixed",
			"inset-0",
			"m-auto",
			"w-fit",
		);
	});

	it("bounds a small dialog between the narrow pair unless a size is named", () => {
		render(Dialog, { props: { title: "Create Branch", children: body } });

		expect(screen.getByRole("dialog")).toHaveClass(
			"min-w-dialog-min",
			"max-w-dialog-max",
		);
	});

	it("bounds a medium dialog between the wide pair", () => {
		render(Dialog, {
			props: { title: "Merge commit message", size: "md", children: body },
		});

		expect(screen.getByRole("dialog")).toHaveClass(
			"min-w-dialog-lg-min",
			"max-w-dialog-lg-max",
		);
	});

	it("opens a named search palette with the search field at the top", () => {
		render(Dialog, {
			props: { title: "Search files", variant: "palette", children: body },
		});

		expect(
			screen.getByRole("dialog", { name: "Search files" }),
		).toHaveAttribute("open");
		expect(screen.queryByRole("heading")).toBeNull();
	});

	it("opens the palette as a keyed list, which lifts the option its field's arrow keys select in the neutral key fill", () => {
		render(Dialog, {
			props: { title: "Search files", variant: "palette", children: body },
		});

		expect(screen.getByRole("dialog", { name: "Search files" })).toHaveClass(
			"keyed-list",
		);
	});

	it.each(["modal", "anchored"] as const)(
		"lays the buttons that answer it at the trailing edge when it is %s",
		(variant) => {
			render(Dialog, {
				props: { title: "Create Branch", variant, children: body, actions },
			});

			expect(
				screen.getByRole("button", { name: "Create" }).parentElement,
			).toHaveClass("flex", "justify-end", "gap-2");
		},
	);

	it("reports the element's cancel to its caller", async () => {
		const cancels: Event[] = [];
		render(Dialog, {
			props: {
				title: "Create Branch",
				oncancel: (event) => cancels.push(event),
				children: body,
			},
		});

		await fireEvent(screen.getByRole("dialog"), new Event("cancel"));

		expect(cancels).toHaveLength(1);
	});

	it("reports a press on the backdrop around a palette as a cancel", async () => {
		const cancels: Event[] = [];
		render(Dialog, {
			props: {
				title: "Search files",
				variant: "palette",
				oncancel: (event) => cancels.push(event),
				children: body,
			},
		});

		await pressAt(screen.getByRole("dialog"), OUTSIDE);

		expect(cancels).toHaveLength(1);
	});

	it("keeps a palette open on a press inside it", async () => {
		const cancels: Event[] = [];
		render(Dialog, {
			props: {
				title: "Search files",
				variant: "palette",
				oncancel: (event) => cancels.push(event),
				children: body,
			},
		});

		await pressAt(screen.getByText("Body"), OUTSIDE);

		expect(cancels).toHaveLength(0);
	});

	it("keeps a palette open when a press inside it is let go over the backdrop", async () => {
		const cancels: Event[] = [];
		render(Dialog, {
			props: {
				title: "Search files",
				variant: "palette",
				oncancel: (event) => cancels.push(event),
				children: body,
			},
		});
		const dialog = screen.getByRole("dialog");

		await fireEvent.pointerDown(screen.getByText("Body"), OUTSIDE);
		await fireEvent.pointerUp(dialog, OUTSIDE);

		expect(cancels).toHaveLength(0);
	});

	it("keeps a modal open on a press on its backdrop", async () => {
		const cancels: Event[] = [];
		render(Dialog, {
			props: {
				title: "Create Branch",
				oncancel: (event) => cancels.push(event),
				children: body,
			},
		});

		await pressAt(screen.getByRole("dialog"), OUTSIDE);

		expect(cancels).toHaveLength(0);
	});

	it("opens an anchored dialog with show, which leaves the rest of the app live", () => {
		const show = vi.spyOn(HTMLDialogElement.prototype, "show");
		const showModal = vi.spyOn(HTMLDialogElement.prototype, "showModal");
		onTestFinished(() => {
			vi.restoreAllMocks();
		});

		render(Dialog, {
			props: { title: "Reword", variant: "anchored", children: body },
		});

		expect(screen.getByRole("dialog", { name: "Reword" })).toHaveAttribute(
			"open",
		);
		expect(show).toHaveBeenCalledOnce();
		expect(showModal).not.toHaveBeenCalled();
	});

	it("lays an anchored dialog in the box its caller places, on the surface", () => {
		render(Dialog, {
			props: { title: "Reword", variant: "anchored", children: body },
		});

		const dialog = screen.getByRole("dialog");
		expect(dialog).toHaveClass("static", "m-0", "w-auto", "bg-surface");
		expect(dialog).not.toHaveClass("fixed");
		expect(dialog).not.toHaveClass("bg-surface-raised");
	});

	it("titles an anchored dialog in the muted callout step at the 1.5 leading", () => {
		render(Dialog, {
			props: { title: "Reword", variant: "anchored", children: body },
		});

		expect(screen.getByRole("heading", { name: "Reword" })).toHaveClass(
			"text-callout",
			"leading-normal",
			"text-text-muted",
		);
	});

	describe("as a window", () => {
		const sidebar = createRawSnippet(() => ({
			render: () => "<nav>Sections</nav>",
		}));

		function aWindow() {
			const closes: string[] = [];
			render(Dialog, {
				props: {
					title: "Settings",
					variant: "window",
					onclose: () => closes.push("closed"),
					sidebar,
					children: body,
				},
			});

			return closes;
		}

		it("takes the window's frame, fixed and centred over the app", () => {
			aWindow();

			expect(screen.getByRole("dialog", { name: "Settings" })).toHaveClass(
				"window",
				"fixed",
				"inset-0",
				"m-auto",
			);
		});

		it("asks to close from the button in its title bar", async () => {
			const closes = aWindow();

			await fireEvent.click(screen.getByRole("button", { name: "Close" }));

			expect(closes).toEqual(["closed"]);
		});

		it("asks to close on Escape, and stays open until its caller takes it down", async () => {
			const closes = aWindow();
			const cancel = new Event("cancel", { cancelable: true });

			await fireEvent(screen.getByRole("dialog"), cancel);

			expect(closes).toEqual(["closed"]);
			expect(cancel.defaultPrevented).toBe(true);
		});

		it("reads its sidebar before its body", () => {
			aWindow();

			expect(screen.getByRole("dialog")).toHaveTextContent(
				/Settings\s*Sections\s*Body/,
			);
		});

		it("takes the focus itself on opening, so no control in it shows a ring", () => {
			aWindow();

			expect(document.activeElement).toBe(screen.getByRole("dialog"));
		});

		it("lets its body scroll on its own", () => {
			aWindow();

			expect(screen.getByText("Body").parentElement).toHaveClass(
				"overflow-y-auto",
			);
		});
	});

	it("passes a test id through to the element", () => {
		render(Dialog, {
			props: {
				title: "Create Branch",
				"data-testid": "editor",
				children: body,
			},
		});

		expect(screen.getByTestId("editor")).toBe(screen.getByRole("dialog"));
	});
});

/** A point clear of the box, which jsdom lays out empty at the origin. */
const OUTSIDE = { clientX: 500, clientY: 500 };

async function pressAt(
	target: Element,
	point: { clientX: number; clientY: number },
) {
	await fireEvent.pointerDown(target, point);
	await fireEvent.pointerUp(target, point);
}
