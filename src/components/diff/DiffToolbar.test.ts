import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import { restoreLayout, stubLayout } from "../../__tests__/helpers/layout-stub";
import { drawPageIn, isChosen } from "../../__tests__/helpers/page-fonts.js";
import { FILE_LABEL_STYLE } from "../../lib/file-label-style.svelte.js";
import { SHOW_DELAY_MS } from "../../lib/tooltip.js";
import DiffToolbar from "./DiffToolbar.svelte";

const baseProps = {
	takesComments: true,
	contentMode: "hunk" as const,
	layoutMode: "inline" as const,
	renderMode: "source" as const,
	renderedStyle: "copies" as const,
	oncontentmodechange: () => {},
	onlayoutmodechange: () => {},
	onrendermodechange: () => {},
	onrenderedstylechange: () => {},
	diffKind: "commit" as const,
	hunkOperationInFlight: false,
	ignoreWhitespace: false,
	showInvisibles: false,
	wordWrap: false,
	onignorewhitespacechange: () => {},
	onshowinvisibleschange: () => {},
	onwordwrapchange: () => {},
	lineCredit: true,
	offersLineCredit: true,
	onlinecreditchange: () => {},
	onstagefile: () => {},
	onunstagefile: () => {},
	ondiscardfile: () => {},
	oncommentfile: () => {},
	onclose: () => {},
};

describe("DiffToolbar review actions", () => {
	it("offers Comment File where the diff takes comments", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs", takesComments: true },
		});

		expect(
			screen.getByRole("button", { name: "Comment File" }),
		).toBeInTheDocument();
	});

	it("labels the scope of the file actions", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs", takesComments: true },
		});

		const actions = screen.getByRole("group", { name: "File actions" });
		expect(actions).toHaveTextContent("File");
		expect(
			within(actions).getByRole("button", { name: "Comment File" }),
		).toBeInTheDocument();
	});

	it("offers no Comment File where the diff takes none", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				takesComments: false,
			},
		});

		expect(screen.queryByRole("button", { name: "Comment File" })).toBeNull();
	});
});

describe("DiffToolbar comment badge", () => {
	it("counts the file's threads by state beside its path", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				commentTally: { open: 2, addressed: 1 },
			},
		});

		expect(
			screen.getByRole("img", {
				name: "3 review comments, 2 open and 1 addressed",
			}),
		).toBeInTheDocument();
	});
});

describe("DiffToolbar Source|Rendered toggle", () => {
	it("shows the toggle when the selected file is markdown", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "README.md" },
		});
		expect(screen.getByTitle("Show rendered markdown")).toBeInTheDocument();
	});

	it("hides the toggle for non-markdown files", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs" },
		});
		expect(screen.queryByTitle("Show rendered markdown")).toBeNull();
		expect(screen.queryByTitle("Show source")).toBeNull();
	});

	it("labels the toggle to return to source when already rendered", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "docs/guide.markdown",
				renderMode: "rendered",
			},
		});
		expect(screen.getByTitle("Show source")).toBeInTheDocument();
	});

	it("reports no pressed state beside the action it names", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "docs/guide.markdown",
				renderMode: "rendered",
			},
		});

		expect(screen.getByTitle("Show source")).not.toHaveAttribute(
			"aria-pressed",
		);
	});
});

describe("DiffToolbar content-mode toggle", () => {
	it("offers the toggle for a commit diff", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs", diffKind: "commit" },
		});
		expect(screen.getByTitle("Show full file")).toBeInTheDocument();
	});

	it("offers no toggle in a current-file view", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				diffKind: "current_file",
			},
		});
		expect(screen.queryByTitle("Show full file")).toBeNull();
		expect(screen.queryByTitle("Show hunks")).toBeNull();
	});
});

describe("DiffToolbar invisibles toggle", () => {
	it("disables the button with an explanation in rendered mode", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "README.md",
				renderMode: "rendered",
			},
		});
		const btn = screen.getByTitle(
			"Invisible characters aren't rendered in preview",
		);
		expect(btn).toBeDisabled();
	});

	it("stays enabled in source mode", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "README.md", renderMode: "source" },
		});
		const btn = screen.getByTitle("Show invisible characters");
		expect(btn).toBeEnabled();
		expect(btn.textContent?.trim()).toBe("");
	});
});

describe("DiffToolbar line credit switch", () => {
	it.each([true, false])(
		"shows whether a clicked line's author is shown (%s)",
		(shown) => {
			render(DiffToolbar, {
				props: { ...baseProps, selectedPath: "src/main.rs", lineCredit: shown },
			});

			expect(
				screen.getByRole("button", {
					name: "Show who changed the line you're on",
				}),
			).toHaveAttribute("aria-pressed", String(shown));
		},
	);

	it("asks to turn the credit off while it is on", async () => {
		const asked: boolean[] = [];
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				lineCredit: true,
				onlinecreditchange: (shown: boolean) => asked.push(shown),
			},
		});

		await fireEvent.click(
			screen.getByRole("button", {
				name: "Show who changed the line you're on",
			}),
		);

		expect(asked).toEqual([false]);
	});

	it("offers no switch where the diff credits no line", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				offersLineCredit: false,
			},
		});

		expect(
			screen.queryByRole("button", {
				name: "Show who changed the line you're on",
			}),
		).not.toBeInTheDocument();
	});
});

describe("DiffToolbar file history", () => {
	it("opens the file's history", async () => {
		let opened = 0;
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				onfilehistory: () => opened++,
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "File history" }));

		expect(opened).toBe(1);
	});

	it.each([true, false])(
		"shows whether the file's history is open (%s)",
		(open) => {
			render(DiffToolbar, {
				props: {
					...baseProps,
					selectedPath: "src/main.rs",
					onfilehistory: () => {},
					fileHistoryOpen: open,
				},
			});

			expect(
				screen.getByRole("button", { name: "File history" }),
			).toHaveAttribute("aria-pressed", String(open));
		},
	);

	it("offers no history where the diff has none to list", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs" },
		});

		expect(
			screen.queryByRole("button", { name: "File history" }),
		).not.toBeInTheDocument();
	});

	it("follows the file shown into a history of its own", async () => {
		let followed = 0;
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/retry.test.ts",
				followFile: {
					title: "Follow retry.test.ts from f17e3f4",
					onfollow: () => followed++,
				},
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Follow file" }));

		expect(followed).toBe(1);
	});

	it("offers Follow file in place of the history toggle", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/retry.test.ts",
				onfilehistory: () => {},
				followFile: {
					title: "Follow retry.test.ts from f17e3f4",
					onfollow: () => {},
				},
			},
		});

		expect(
			screen.queryByRole("button", { name: "File history" }),
		).not.toBeInTheDocument();
	});
});

describe("DiffToolbar toggles", () => {
	it("marks the toggles that are on as pressed", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				ignoreWhitespace: true,
				showInvisibles: true,
			},
		});

		expect(screen.getByTitle("Ignore whitespace changes")).toHaveAttribute(
			"aria-pressed",
			"true",
		);
		expect(screen.getByTitle("Show invisible characters")).toHaveAttribute(
			"aria-pressed",
			"true",
		);
		expect(screen.getByTitle("Side-by-side view")).not.toHaveAttribute(
			"aria-pressed",
		);
	});

	it("keeps unavailable file staging focusable and explains why", async () => {
		const stageFile = vi.fn();
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				diffKind: "unstaged",
				ignoreWhitespace: true,
				onstagefile: stageFile,
			},
		});

		const stage = screen.getByRole("button", { name: /Stage File/ });
		stage.focus();
		await fireEvent.click(stage);

		expect(stage).toHaveFocus();
		expect(stage).toHaveAttribute("aria-disabled", "true");
		expect(stage).toHaveAccessibleDescription(
			"Staging is disabled while whitespace changes are ignored",
		);
		expect(stageFile).not.toHaveBeenCalled();
		expect(screen.getByRole("button", { name: "Discard File" })).toBeEnabled();
	});

	it.each([
		["unstaged", "Stage File"],
		["staged", "Unstage File"],
	] as const)(
		"offers %s staging of a file it shows no lines for, whatever the whitespace setting",
		(diffKind, name) => {
			render(DiffToolbar, {
				props: {
					...baseProps,
					selectedPath: "assets/logo.png",
					diffKind,
					ignoreWhitespace: true,
					showsLines: false,
				},
			});

			const button = screen.getByRole("button", { name });
			expect(button).toBeEnabled();
			expect(button).not.toHaveAccessibleDescription(
				"Staging is disabled while whitespace changes are ignored",
			);
		},
	);

	it("closes the pane from a labelled control", async () => {
		let closes = 0;
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				onclose: () => {
					closes += 1;
				},
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));

		expect(closes).toBe(1);
	});
});

describe("DiffToolbar file staging", () => {
	it("shows the staging tooltip again when an operation finishes", async () => {
		vi.useFakeTimers();
		try {
			const props = {
				...baseProps,
				diffKind: "unstaged" as const,
				selectedPath: "src/main.rs",
				hunkOperationInFlight: true,
			};
			const { rerender } = render(DiffToolbar, { props });
			const stageFile = screen.getByRole("button", { name: "Stage File" });

			await rerender({ ...props, hunkOperationInFlight: false });
			await fireEvent.mouseEnter(stageFile);
			vi.advanceTimersByTime(SHOW_DELAY_MS);

			expect(screen.getByText("Stage File")).toBeVisible();
			await rerender(props);
			expect(screen.queryByText("Stage File")).toBeNull();
		} finally {
			vi.useRealTimers();
		}
	});

	it.each([
		{ diffKind: "unstaged", name: "Stage File", handler: "onstagefile" },
		{ diffKind: "staged", name: "Unstage File", handler: "onunstagefile" },
	] as const)(
		"acts once on a double click of $name",
		async ({ diffKind, name, handler }) => {
			const act = vi.fn();
			render(DiffToolbar, {
				props: {
					...baseProps,
					selectedPath: "src/main.rs",
					diffKind,
					[handler]: act,
				},
			});
			const button = screen.getByRole("button", { name });

			await fireEvent.click(button, { detail: 1 });
			await fireEvent.click(button, { detail: 2 });

			expect(act).toHaveBeenCalledTimes(1);
		},
	);
});

describe("DiffToolbar in a narrow pane", () => {
	afterEach(() => {
		vi.unstubAllGlobals();
	});

	async function renderAt(
		width: number,
		props: Partial<ComponentProps<typeof DiffToolbar>>,
	) {
		const toolbar = reportWidthOf(
			(target) => target.classList.contains("toolbar"),
			width,
		);
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs", ...props },
		});
		await tick();
		return toolbar;
	}

	const FILE_ACTIONS = [
		{ name: "Comment File", diffKind: "commit" },
		{ name: "Discard File", diffKind: "unstaged" },
		{ name: "Stage File", diffKind: "unstaged" },
		{ name: "Unstage File", diffKind: "staged" },
	] as const;

	it.each(FILE_ACTIONS)(
		"shows $name as a labelled icon",
		({ name, diffKind }) => {
			render(DiffToolbar, {
				props: { ...baseProps, selectedPath: "src/main.rs", diffKind },
			});

			const action = screen.getByRole("button", { name });
			expect(action).not.toHaveTextContent(name);
			expect(action.querySelector("svg")).not.toBeNull();
		},
	);

	it("shows no tooltip on the way back where it spells out its label", async () => {
		await renderAt(1000, { backLabel: "Review" });

		expect(screen.getByRole("button", { name: "Review" })).not.toHaveAttribute(
			"title",
		);
	});

	it("draws the way back as its chevron where its label does not fit", async () => {
		await renderAt(300, { backLabel: "Review" });

		expect(
			screen.getByRole("button", { name: "Review" }),
		).not.toHaveTextContent("Review");
	});
});

describe("DiffToolbar way back", () => {
	it("goes back to where the diff was opened from", async () => {
		let closes = 0;
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				backLabel: "Review",
				onclose: () => {
					closes += 1;
				},
			},
		});

		await fireEvent.click(screen.getByRole("button", { name: "Review" }));

		expect(closes).toBe(1);
	});

	it("offers no way back where the diff has nothing behind it", () => {
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs" },
		});

		expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
	});
});

describe("DiffToolbar word wrap toggle", () => {
	afterEach(restoreLayout);

	it("offers word wrap when the diff font is fixed-pitch", () => {
		stubLayout({ width: 900, height: 400 });

		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs" },
		});

		const toggle = screen.getByTitle("Toggle word wrap") as HTMLButtonElement;
		expect(toggle.disabled).toBe(false);
		expect(toggle.textContent?.trim()).toBe("");
	});

	it("disables the toggle with an explanation when the font is not fixed-pitch", () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") ? { width: 1200 } : undefined,
		});

		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs" },
		});

		const toggle = screen.getByTitle(
			"Word wrap needs a fixed-pitch diff font",
		) as HTMLButtonElement;
		expect(toggle.disabled).toBe(true);
	});

	it("disables the toggle once the font chosen is not fixed-pitch", async () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") && isChosen("monospace")
					? { width: 1200 }
					: undefined,
		});
		render(DiffToolbar, {
			props: { ...baseProps, selectedPath: "src/main.rs" },
		});

		await drawPageIn({ monospace: "Proportional" });

		expect(
			screen.getByTitle("Word wrap needs a fixed-pitch diff font"),
		).toBeDisabled();
	});
});

describe("DiffToolbar rendered markdown", () => {
	// Inline rendered markdown always shows the merged copy now, so there is no
	// style to choose and no control for it.
	it("offers no merged-style control", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "README.md",
				renderMode: "rendered" as const,
			},
		});

		expect(screen.queryByTitle("Show merged changes")).toBeNull();
		expect(screen.queryByTitle("Show before and after copies")).toBeNull();
	});

	// Split still shows the before/after columns, so side-by-side stays reachable
	// for markdown: nothing disables the layout toggle any more.
	it("leaves the layout toggle enabled for a rendered markdown file", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "README.md",
				renderMode: "rendered" as const,
			},
		});

		expect(screen.getByTitle("Side-by-side view")).toBeEnabled();
	});
});

describe("DiffToolbar file header", () => {
	it("shows both full paths for a rename with Full Path selected", () => {
		render(DiffToolbar, {
			context: new Map([[FILE_LABEL_STYLE, { current: "full-path" }]]),
			props: {
				...baseProps,
				selectedPath: "review/new.ts",
				selectedOldPath: "review/old.ts",
				selectedStatus: "Renamed",
			},
		});
		const title = "review/old.ts → review/new.ts";
		expect(screen.getByTitle(title).textContent?.trim()).toBe(title);
		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			"review/new.ts",
		);
	});

	it("marks the file with its status letter", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				selectedStatus: "Added" as const,
			},
		});
		expect(screen.getByTitle("Added")).toHaveTextContent("A");
	});

	it("offers both exact paths for a rename and identifies its destination", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "review/new.ts",
				selectedStatus: "Renamed",
				selectedOldPath: "review/old.ts",
			},
		});

		const label = screen.getByTitle("review/old.ts → review/new.ts");
		expect(label).toHaveTextContent(/^old\.ts → new\.ts review$/);
		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			"review/new.ts",
		);
	});

	it("offers the exact path while leading with the filename", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				selectedPath: "src/main.rs",
				selectedStatus: "Modified",
			},
		});

		expect(screen.getByTitle("src/main.rs")).toHaveTextContent(
			/^main\.rs src$/,
		);
		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			"src/main.rs",
		);
	});

	it("shows no badge until a file is selected", () => {
		render(DiffToolbar, { props: { ...baseProps, selectedPath: null } });
		expect(screen.queryByTestId("diff-status-badge")).toBeNull();
	});
});
