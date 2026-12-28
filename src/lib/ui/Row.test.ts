import { fireEvent, render, screen } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Row from "./Row.svelte";

const name = createRawSnippet(() => ({
	render: () => "<span>topic</span>",
}));

const eye = createRawSnippet(() => ({
	render: () => "<button type='button' aria-label='Hide topic'></button>",
}));

describe(Row, () => {
	it("draws one primary button named by its label that submits nothing", () => {
		render(Row, { props: { "aria-label": "topic", children: name } });

		expect(screen.getByRole("button", { name: "topic" })).toHaveAttribute(
			"type",
			"button",
		);
	});

	// WebKit leaves a plain button out of the Tab order and does not focus it on a click.
	// An explicit tabindex makes it take both.
	it("puts the primary button in the tab order by an explicit tabindex", () => {
		render(Row, { props: { "aria-label": "topic", children: name } });

		expect(screen.getByRole("button", { name: "topic" })).toHaveAttribute(
			"tabindex",
			"0",
		);
	});

	it.each(["option", "treeitem"] as const)(
		"leaves the tab order to its list as a %s",
		(role) => {
			render(Row, { props: { role, children: name } });

			expect(screen.getByRole(role)).toHaveAttribute("tabindex", "-1");
		},
	);

	it("claims no selection outside a list or a tree", () => {
		render(Row, { props: { "aria-label": "topic", children: name } });

		expect(screen.getByRole("button", { name: "topic" })).not.toHaveAttribute(
			"aria-selected",
		);
	});

	it("draws its actions beside the primary button, never inside it", () => {
		render(Row, {
			props: { "aria-label": "topic", children: name, actions: eye },
		});

		const primary = screen.getByRole("button", { name: "topic" });
		const action = screen.getByRole("button", { name: "Hide topic" });
		expect(primary).not.toContainElement(action);
	});

	it("keeps a click on an action away from the primary button", async () => {
		const clicks: MouseEvent[] = [];
		render(Row, {
			props: {
				"aria-label": "topic",
				onclick: (event) => clicks.push(event),
				children: name,
				actions: eye,
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Hide topic" }));

		expect(clicks).toHaveLength(0);
	});

	it.each([
		["click", "onclick"],
		["dblClick", "ondblclick"],
		["contextMenu", "oncontextmenu"],
	] as const)(
		"reports a %s on the row to its caller",
		async (gesture, prop) => {
			const seen: Event[] = [];
			render(Row, {
				props: {
					"aria-label": "topic",
					[prop]: (event: Event) => seen.push(event),
					children: name,
				},
			});

			await fireEvent[gesture](screen.getByRole("button", { name: "topic" }));

			expect(seen).toHaveLength(1);
		},
	);

	it("paints the hover color under the pointer unless a tone is named", () => {
		const { container } = render(Row, {
			props: { "aria-label": "topic", children: name },
		});

		expect(container.firstElementChild).toHaveClass(
			"text-text",
			"hover:bg-hover",
		);
	});

	it("mutes its text and still paints the hover color when muted", () => {
		const { container } = render(Row, {
			props: { tone: "muted", "aria-label": "topic", children: name },
		});

		expect(container.firstElementChild).toHaveClass(
			"text-text-muted",
			"hover:bg-hover",
		);
	});

	it("strengthens the current one's text, which the pointer does not change", () => {
		const { container } = render(Row, {
			props: { tone: "current", "aria-label": "topic", children: name },
		});

		const row = container.firstElementChild;
		expect(row).toHaveClass("text-text-strong");
		expect(row).not.toHaveClass("hover:bg-hover");
	});

	it("says it is busy and dims its text once the work has taken a while", () => {
		const { container } = render(Row, {
			props: { busy: true, "aria-label": "topic", children: name },
		});

		expect(screen.getByRole("button", { name: "topic" })).toHaveAttribute(
			"aria-busy",
			"true",
		);
		expect(container.firstElementChild).toHaveClass(
			"text-text",
			"animate-dim-late",
		);
	});

	it("reveals its actions under the pointer or focus unless told to keep them", () => {
		render(Row, {
			props: { "aria-label": "topic", children: name, actions: eye },
		});

		expect(
			screen.getByRole("button", { name: "Hide topic" }).parentElement,
		).toHaveClass("group-hover:flex", "group-focus-within:flex");
	});

	it("leaves its actions hidden under focus when only the pointer reveals them", () => {
		render(Row, {
			props: {
				reveal: "pointer",
				"aria-label": "topic",
				children: name,
				actions: eye,
			},
		});

		const actions = screen.getByRole("button", {
			name: "Hide topic",
		}).parentElement;
		expect(actions).toHaveClass("group-hover:flex");
		expect(actions).not.toHaveClass("group-focus-within:flex");
	});

	describe("when told to keep its actions' room", () => {
		it.each([
			["the pointer or focus", "hover", true],
			["the pointer alone", "pointer", false],
		] as const)(
			"reveals them under %s without moving its label",
			(_terms, reveal, underFocus) => {
				render(Row, {
					props: {
						reveal,
						keepsActionRoom: true,
						"aria-label": "topic",
						children: name,
						actions: eye,
					},
				});

				const actions = screen.getByLabelText("Hide topic").parentElement;
				expect(actions).toHaveClass("invisible", "group-hover:visible");
				expect(actions).not.toHaveClass("hidden");
				expect(actions?.classList.contains("group-focus-within:visible")).toBe(
					underFocus,
				);
			},
		);
	});

	it("holds the right inset in the action column when it has no actions", () => {
		const { container } = render(Row, {
			props: { "aria-label": "topic", children: name },
		});

		expect(container.querySelector("button + div")).toHaveClass("min-w-2");
	});

	describe("when it heads a section", () => {
		it("takes the bar height, with no hover color", () => {
			const { container } = render(Row, {
				props: { variant: "header", "aria-label": "Branches", children: name },
			});

			const row = container.firstElementChild;
			expect(row).toHaveClass("h-bar");
			expect(row).not.toHaveClass("hover:bg-hover");
		});
	});

	describe("when it runs flush with the list's edges", () => {
		it("runs the hover color to those edges", () => {
			const { container } = render(Row, {
				props: { variant: "flush", "aria-label": "stash", children: name },
			});

			const row = container.firstElementChild;
			expect(row).toHaveClass("hover:bg-hover");
			expect(row).not.toHaveClass("rounded");
		});

		it("insets its actions from the edge it runs to", () => {
			const { container } = render(Row, {
				props: {
					variant: "flush",
					"aria-label": "stash",
					children: name,
					actions: eye,
				},
			});

			expect(container.querySelector("button + div")).toHaveClass("pr-2");
		});

		it("keeps the default cursor", () => {
			render(Row, {
				props: { variant: "flush", "aria-label": "stash", children: name },
			});

			const primary = screen.getByRole("button", { name: "stash" });
			expect(primary).toHaveClass("cursor-default");
			expect(primary).not.toHaveClass("cursor-pointer");
		});
	});

	describe("when it heads a panel's section", () => {
		it("takes the bar height, with no hover color", () => {
			const { container } = render(Row, {
				props: { variant: "band", "aria-label": "Staged", children: name },
			});

			const row = container.firstElementChild;
			expect(row).toHaveClass("h-bar");
			expect(row).not.toHaveClass("hover:bg-hover");
		});
	});

	describe("when it is an entry of a list that stands alone", () => {
		it("rounds the hover color it paints", () => {
			const { container } = render(Row, {
				props: { variant: "entry", "aria-label": "trunk", children: name },
			});

			expect(container.firstElementChild).toHaveClass(
				"rounded",
				"hover:bg-hover",
			);
		});

		it("leaves the hover color to the element around it when told to", () => {
			const { container } = render(Row, {
				props: {
					variant: "entry",
					hover: false,
					"aria-label": "trunk",
					children: name,
				},
			});

			expect(container.firstElementChild).not.toHaveClass("hover:bg-hover");
		});

		it("fades its actions in under the pointer or focus and keeps their width", () => {
			render(Row, {
				props: {
					variant: "entry",
					reveal: "fade",
					"aria-label": "trunk",
					children: name,
					actions: eye,
				},
			});

			const shown = screen.getByLabelText("Hide topic").parentElement;
			expect(shown).toHaveClass(
				"group-hover:opacity-100",
				"group-focus-within:opacity-100",
				"motion-reduce:transition-none",
			);
			expect(shown).not.toHaveClass("hidden");
		});

		describe("with a detail", () => {
			const detail = createRawSnippet(() => ({
				render: () => "<span>r7k2</span>",
			}));

			it("draws the detail inside the primary button", () => {
				render(Row, {
					props: {
						variant: "entry",
						"aria-label": "trunk",
						children: name,
						detail,
					},
				});

				expect(screen.getByRole("button", { name: "trunk" })).toContainElement(
					screen.getByText("r7k2"),
				);
			});

			it("gives the label the whole width while the actions stand on the detail's line", () => {
				render(Row, {
					props: {
						variant: "entry",
						"aria-label": "trunk",
						children: name,
						detail,
						actions: eye,
						actionsLine: "detail",
						reveal: "always",
					},
				});

				expect(screen.getByText("topic").parentElement).toHaveClass(
					"col-span-2",
				);
				expect(screen.getByText("r7k2").parentElement).not.toHaveClass(
					"col-span-2",
				);
				expect(
					screen.getByRole("button", { name: "Hide topic" }).parentElement
						?.parentElement,
				).toHaveClass("row-start-2");
			});
		});
	});

	describe("when it names the rows under it in a scrolling list", () => {
		it("paints no hover color", () => {
			const { container } = render(Row, {
				props: {
					variant: "title",
					"aria-label": "src/main.ts",
					children: name,
				},
			});

			const row = container.firstElementChild;
			expect(row).not.toHaveClass("hover:bg-hover");
		});
	});

	describe("when it parts two runs of rows", () => {
		it("mutes its text and paints no hover color", () => {
			const { container } = render(Row, {
				props: {
					variant: "divider",
					tone: "muted",
					"aria-label": "Conflict 1",
					children: name,
				},
			});

			const row = container.firstElementChild;
			expect(row).toHaveClass("text-text-muted");
			expect(row).not.toHaveClass("hover:bg-hover");
		});

		it("leaves the line above it to the bar it starts right under", () => {
			const { container } = render(Row, {
				props: { variant: "divider", first: true, children: name },
			});

			const row = container.firstElementChild;
			expect(row).toHaveClass("shadow-hairline");
			expect(row).not.toHaveClass("row-ruled");
		});
	});

	describe("when it fills a frame its caller sizes and paints", () => {
		it("paints no hover color of its own", () => {
			const { container } = render(Row, {
				props: { variant: "fill", "aria-label": "Conflict 1", children: name },
			});

			expect(container.firstElementChild).not.toHaveClass("hover:bg-hover");
		});
	});

	describe("when it is an item of a list or a tree", () => {
		it("takes the hover color and the pointer", () => {
			const { container } = render(Row, {
				props: { variant: "item", "aria-label": "a.ts", children: name },
			});

			expect(container.firstElementChild).toHaveClass("hover:bg-hover");
			expect(screen.getByRole("button", { name: "a.ts" })).toHaveClass(
				"cursor-pointer",
			);
		});

		it("indents its label by the length it is handed", () => {
			const { container } = render(Row, {
				props: {
					variant: "item",
					indent: "40px",
					"aria-label": "a.ts",
					children: name,
				},
			});

			const label = container.querySelector<HTMLElement>("button > span");
			expect(label?.style.paddingLeft).toBe("40px");
		});

		it("insets its actions from the edge it runs to", () => {
			const { container } = render(Row, {
				props: {
					variant: "item",
					"aria-label": "a.ts",
					children: name,
					actions: eye,
				},
			});

			expect(container.querySelector("button + div")).toHaveClass("pr-2");
		});
	});

	describe("when it folds the items under it", () => {
		it("takes the hover color of the rows it folds and the pointer", () => {
			const { container } = render(Row, {
				props: { variant: "parent", "aria-label": "src", children: name },
			});

			expect(container.firstElementChild).toHaveClass("hover:bg-hover");
			expect(screen.getByRole("button", { name: "src" })).toHaveClass(
				"cursor-pointer",
			);
		});

		it("indents its label by the length it is handed", () => {
			const { container } = render(Row, {
				props: {
					variant: "parent",
					indent: "24px",
					"aria-label": "src",
					children: name,
				},
			});

			const label = container.querySelector<HTMLElement>("button > span");
			expect(label?.style.paddingLeft).toBe("24px");
		});
	});

	describe("when a list or a tree owns it", () => {
		it.each(["option", "treeitem"] as const)(
			"takes the %s role in place of the button's",
			(role) => {
				render(Row, {
					props: {
						role,
						selected: false,
						"aria-label": "a.ts",
						children: name,
					},
				});

				expect(screen.getByRole(role, { name: "a.ts" })).toHaveAttribute(
					"aria-selected",
					"false",
				);
			},
		);

		it("marks the selected one, which the pointer does not repaint", () => {
			const { container } = render(Row, {
				props: {
					variant: "item",
					role: "option",
					selected: true,
					"aria-label": "a.ts",
					children: name,
				},
			});

			expect(
				screen.getByRole("option", { selected: true }),
			).toBeInTheDocument();
			expect(container.firstElementChild).not.toHaveClass("hover:bg-hover");
		});
	});
});
