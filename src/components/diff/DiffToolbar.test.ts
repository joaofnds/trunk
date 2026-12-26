import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import { TooltipPage } from "../../__tests__/helpers/hovered-tooltip.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { drawPageIn, isChosen } from "../../__tests__/helpers/page-fonts.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	NOTHING_SHOWN,
	shownFile,
} from "../../__tests__/helpers/shown-file-header.js";
import type { ViewToggle } from "../../lib/diff/diff-view-menu.js";
import { FILE_LABEL_STYLE } from "../../lib/files/file-label-style.svelte.js";
import type { StagingAction } from "../../lib/staging/working-tree-file.js";
import DiffToolbar from "./DiffToolbar.svelte";

const MAIN = shownFile("src/main.rs");

const baseProps = {
	shown: MAIN,
	preferences: preferencesWith({}),
	contentMode: "hunk" as const,
	renderMode: "source" as const,
	oncontentmodechange: () => {},
	onlayoutmodechange: () => {},
	onrendermodechange: () => {},
	takesComments: true,
	staging: false,
	onstaging: () => {},
	oncommentfile: () => {},
	onclose: () => {},
	navigation: null,
	commentTally: null,
	blame: null,
	onblameretry: () => {},
	fileHistory: null,
	onmore: () => {},
	backLabel: null,
};

let offered: ViewToggle[] = [];
afterEach(() => {
	offered = [];
});

async function openMore(): Promise<void> {
	await fireEvent.click(
		screen.getByRole("button", { name: "More view options" }),
	);
}

async function moreToggle(text: string): Promise<ViewToggle> {
	await openMore();
	const toggle = offered.find((offer) => offer.text === text);
	if (toggle === undefined) throw new Error(`More offers no "${text}"`);

	return toggle;
}

describe("DiffToolbar review actions", () => {
	it("offers Comment File where the diff takes comments", () => {
		render(DiffToolbar, {
			props: { ...baseProps, takesComments: true },
		});

		expect(
			screen.getByRole("button", { name: "Comment File" }),
		).toBeInTheDocument();
	});

	it("labels the scope of the file actions", () => {
		render(DiffToolbar, {
			props: { ...baseProps, takesComments: true },
		});

		const actions = screen.getByRole("group", { name: "File actions" });
		expect(actions).toHaveTextContent("File");
		expect(
			within(actions).getByRole("button", { name: "Comment File" }),
		).toBeInTheDocument();
	});

	it("offers no Comment File where the diff shows no one file", () => {
		render(DiffToolbar, { props: { ...baseProps, shown: NOTHING_SHOWN } });

		expect(screen.queryByRole("button", { name: "Comment File" })).toBeNull();
	});

	it("offers no Comment File on a current file", () => {
		render(DiffToolbar, {
			props: { ...baseProps, shown: { ...MAIN, kind: "current_file" } },
		});

		expect(screen.queryByRole("button", { name: "Comment File" })).toBeNull();
	});

	it("offers no Comment File where the diff takes none", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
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
			props: { ...baseProps, shown: shownFile("README.md") },
		});
		expect(
			screen.getByRole("button", { name: "Show rendered markdown" }),
		).toBeInTheDocument();
	});

	it("hides the toggle for non-markdown files", () => {
		render(DiffToolbar, {
			props: { ...baseProps },
		});
		expect(
			screen.queryByRole("button", { name: "Show rendered markdown" }),
		).toBeNull();
		expect(screen.queryByRole("button", { name: "Show source" })).toBeNull();
	});

	it("labels the toggle to return to source when already rendered", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("docs/guide.markdown"),
				renderMode: "rendered",
			},
		});
		expect(
			screen.getByRole("button", { name: "Show source" }),
		).toBeInTheDocument();
	});

	it("reports no pressed state beside the action it names", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("docs/guide.markdown"),
				renderMode: "rendered",
			},
		});

		expect(
			screen.getByRole("button", { name: "Show source" }),
		).not.toHaveAttribute("aria-pressed");
	});
});

describe("DiffToolbar content-mode toggle", () => {
	it("offers the toggle for a commit diff", () => {
		render(DiffToolbar, {
			props: baseProps,
		});
		expect(
			screen.getByRole("button", { name: "Show full file" }),
		).toBeInTheDocument();
	});

	it("offers no toggle in a current-file view", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: { ...MAIN, kind: "current_file" },
			},
		});
		expect(screen.queryByRole("button", { name: "Show full file" })).toBeNull();
		expect(screen.queryByRole("button", { name: "Show hunks" })).toBeNull();
	});
});

describe("DiffToolbar invisibles toggle", () => {
	it("cannot show invisible characters in rendered mode", async () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("README.md"),
				renderMode: "rendered",
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		const invisibles = await moreToggle("Show invisible characters");

		expect(invisibles.enabled).toBe(false);
	});

	it("can show invisible characters in source mode", async () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("README.md"),
				renderMode: "source",
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		const invisibles = await moreToggle("Show invisible characters");

		expect(invisibles.enabled).toBe(true);
	});
});

describe("DiffToolbar file history", () => {
	it("opens the file's history", async () => {
		let opened = 0;
		render(DiffToolbar, {
			props: {
				...baseProps,
				fileHistory: { open: false, pending: false, press: () => opened++ },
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
					fileHistory: { open, pending: false, press: () => {} },
				},
			});

			expect(
				screen.getByRole("button", { name: "File history" }),
			).toHaveAttribute("aria-pressed", String(open));
		},
	);

	it("greys the history until the file it lists is known", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				fileHistory: { open: false, pending: true, press: () => {} },
			},
		});

		expect(screen.getByRole("button", { name: "File history" })).toBeDisabled();
	});

	it("offers no history where the diff has none to list", () => {
		render(DiffToolbar, {
			props: { ...baseProps },
		});

		expect(
			screen.queryByRole("button", { name: "File history" }),
		).not.toBeInTheDocument();
	});
});

describe("DiffToolbar toggles", () => {
	it("hands the More menu the toggles that are on as checked", async () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				preferences: preferencesWith({
					ignoreWhitespace: true,
					showInvisibles: true,
				}),
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		await openMore();

		expect(offered.map(({ text, checked }) => [text, checked])).toEqual([
			["Wrap lines", false],
			["Show invisible characters", true],
			["Ignore whitespace changes", true],
		]);
		expect(
			screen.getByRole("button", { name: "Side-by-side view" }),
		).not.toHaveAttribute("aria-pressed");
	});

	it("turns a toggle on through the change it hands the More menu", async () => {
		RepositoryReadHost.untilTestEnds();
		const preferences = preferencesWith({});
		render(DiffToolbar, {
			props: {
				...baseProps,
				preferences,
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		const whitespace = await moreToggle("Ignore whitespace changes");
		whitespace.change(true);

		expect(preferences.ignoreWhitespace.value).toBe(true);
	});

	it("offers no More menu where the diff shows no lines", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("logo.png", { is_binary: true }),
			},
		});

		expect(
			screen.queryByRole("button", { name: "More view options" }),
		).not.toBeInTheDocument();
	});

	it("keeps unavailable file staging focusable and explains why", async () => {
		const asked: StagingAction[] = [];
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: { ...MAIN, kind: "unstaged" },
				preferences: preferencesWith({ ignoreWhitespace: true }),
				onstaging: (action) => asked.push(action),
			},
		});

		const stage = screen.getByRole("button", { name: /Stage File/ });
		stage.focus();
		await fireEvent.click(stage);

		expect(stage).toHaveFocus();
		expect(stage).toBeDisabled();
		expect(stage).toHaveAccessibleDescription(
			"Staging is disabled while whitespace changes are ignored",
		);
		expect(asked).toEqual([]);
		expect(screen.getByRole("button", { name: "Discard File" })).toBeEnabled();
	});

	it.each([
		["unstaged", "Stage File"],
		["staged", "Unstage File"],
	] as const)(
		"offers %s staging of a file it shows no lines for, whatever the whitespace setting",
		(kind, name) => {
			render(DiffToolbar, {
				props: {
					...baseProps,
					shown: {
						...shownFile("assets/logo.png", { is_binary: true }),
						kind,
					},
					preferences: preferencesWith({ ignoreWhitespace: true }),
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
		const tooltips = TooltipPage.untilTestEnds();
		const props = {
			...baseProps,
			shown: { ...MAIN, kind: "unstaged" as const },
			staging: true,
		};
		const { rerender } = render(DiffToolbar, { props });
		await rerender({ ...props, staging: false });

		tooltips.hover(screen.getByRole("button", { name: "Stage File" }));

		expect(tooltips.text).toBe("Stage File");
	});

	it("still names the staging action under the pointer while one runs", async () => {
		const tooltips = TooltipPage.untilTestEnds();
		const props = {
			...baseProps,
			shown: { ...MAIN, kind: "unstaged" as const },
		};
		const { rerender } = render(DiffToolbar, { props });
		tooltips.hover(screen.getByRole("button", { name: "Stage File" }));

		await rerender({ ...props, staging: true });

		expect(tooltips.text).toBe("Stage File");
	});

	it.each([
		{ kind: "unstaged", name: "Stage File", action: "stage" },
		{ kind: "staged", name: "Unstage File", action: "unstage" },
	] as const)(
		"acts once on a double click of $name",
		async ({ kind, name, action }) => {
			const asked: StagingAction[] = [];
			render(DiffToolbar, {
				props: {
					...baseProps,
					shown: { ...MAIN, kind },
					onstaging: (staged) => asked.push(staged),
				},
			});
			const button = screen.getByRole("button", { name });

			await fireEvent.click(button, { detail: 1 });
			await fireEvent.click(button, { detail: 2 });

			expect(asked).toEqual([action]);
		},
	);
});

describe("DiffToolbar in a narrow pane", () => {
	async function renderAt(
		width: number,
		props: Partial<ComponentProps<typeof DiffToolbar>>,
	) {
		const toolbar = reportWidthOf(
			(target) => target.classList.contains("toolbar"),
			width,
		);
		render(DiffToolbar, {
			props: { ...baseProps, ...props },
		});
		await tick();
		return toolbar;
	}

	const FILE_ACTIONS = [
		{ name: "Comment File", kind: "commit" },
		{ name: "Discard File", kind: "unstaged" },
		{ name: "Stage File", kind: "unstaged" },
		{ name: "Unstage File", kind: "staged" },
	] as const;

	it.each(FILE_ACTIONS)("shows $name as a labelled icon", ({ name, kind }) => {
		render(DiffToolbar, {
			props: { ...baseProps, shown: { ...MAIN, kind } },
		});

		const action = screen.getByRole("button", { name });
		expect(action).not.toHaveTextContent(name);
		expect(action.querySelector("svg")).not.toBeNull();
	});

	it("shows no tooltip on the way back where it spells out its label", async () => {
		await renderAt(1000, { backLabel: "Review" });

		expect(screen.getByRole("button", { name: "Review" })).not.toHaveAttribute(
			"data-tooltip",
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
			props: { ...baseProps },
		});

		expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
	});
});

describe("DiffToolbar word wrap toggle", () => {
	it("offers word wrap when the diff font is fixed-pitch", async () => {
		stubLayout({ width: 900, height: 400 });
		render(DiffToolbar, {
			props: {
				...baseProps,
				preferences: preferencesWith({ wordWrap: true }),
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		const wrap = await moreToggle("Wrap lines");

		expect([wrap.enabled, wrap.checked]).toEqual([true, true]);
	});

	it("offers no word wrap when the font is not fixed-pitch", async () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") ? { width: 1200 } : undefined,
		});
		render(DiffToolbar, {
			props: {
				...baseProps,
				preferences: preferencesWith({ wordWrap: true }),
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		const wrap = await moreToggle("Wrap lines");

		expect([wrap.enabled, wrap.checked]).toEqual([false, false]);
	});

	it("offers no word wrap once the font chosen is not fixed-pitch", async () => {
		stubLayout({
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") && isChosen("monospace")
					? { width: 1200 }
					: undefined,
		});
		render(DiffToolbar, {
			props: {
				...baseProps,
				onmore: (_, toggles) => offered.push(...toggles),
			},
		});

		await drawPageIn({ monospace: "Proportional" });

		const wrap = await moreToggle("Wrap lines");
		expect(wrap.enabled).toBe(false);
	});
});

describe("DiffToolbar rendered markdown", () => {
	it("leaves the layout toggle enabled for a rendered markdown file", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("README.md"),
				renderMode: "rendered" as const,
			},
		});

		expect(
			screen.getByRole("button", { name: "Side-by-side view" }),
		).toBeEnabled();
	});
});

describe("DiffToolbar file header", () => {
	const RENAMED = shownFile("review/new.ts", {
		old_path: "review/old.ts",
		status: "Renamed",
	});

	it("shows both full paths for a rename with Full Path selected", () => {
		render(DiffToolbar, {
			context: new Map([[FILE_LABEL_STYLE, { current: "full-path" }]]),
			props: {
				...baseProps,
				shown: RENAMED,
			},
		});
		const title = "review/old.ts → review/new.ts";
		expect(getByTooltip(document.body, title).textContent?.trim()).toBe(title);
		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			"review/new.ts",
		);
	});

	it("marks the file with its status letter", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: shownFile("src/main.rs", { status: "New" }),
			},
		});
		expect(getByTooltip(document.body, "Added")).toHaveTextContent("A");
	});

	it("offers both exact paths for a rename and identifies its destination", () => {
		render(DiffToolbar, {
			props: {
				...baseProps,
				shown: RENAMED,
			},
		});

		const label = getByTooltip(document.body, "review/old.ts → review/new.ts");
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
			},
		});

		expect(getByTooltip(document.body, "src/main.rs")).toHaveTextContent(
			/^main\.rs src$/,
		);
		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			"src/main.rs",
		);
	});

	it("shows no badge until a file is selected", () => {
		render(DiffToolbar, { props: { ...baseProps, shown: NOTHING_SHOWN } });
		expect(screen.queryByTestId("status-letter")).toBeNull();
	});
});
