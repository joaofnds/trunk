import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { modesWith } from "../../__tests__/helpers/diff/diff-modes.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import {
	NOTHING_SHOWN,
	shownFile,
} from "../../__tests__/helpers/diff/shown-file-header.js";
import {
	MAIN_FILE,
	showToolbar,
	showToolbarAt,
} from "../../__tests__/helpers/diff/shown-toolbar.js";
import {
	onceChosen,
	wideLetterW,
} from "../../__tests__/helpers/font-layout.js";
import { TooltipPage } from "../../__tests__/helpers/hovered-tooltip.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { openMoreOptions } from "../../__tests__/helpers/more-view-options.js";
import { drawPageIn } from "../../__tests__/helpers/page-fonts.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { FILE_LABEL_STYLE } from "../../lib/files/file-label-style.svelte.js";
import type { StagingAction } from "../../lib/staging/working-tree-file.js";
import DiffToolbar from "./DiffToolbar.svelte";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(DiffToolbar, () => {
	describe("review actions", () => {
		it("offers Comment file where the diff takes comments", () => {
			showToolbar({ takesComments: true });

			expect(
				screen.getByRole("button", { name: "Comment file" }),
			).toBeInTheDocument();
		});

		it("labels the scope of the file actions", () => {
			showToolbar({ takesComments: true });

			const actions = screen.getByRole("group", { name: "File actions" });
			expect(actions).toHaveTextContent("File");
			expect(
				within(actions).getByRole("button", { name: "Comment file" }),
			).toBeInTheDocument();
		});

		it("offers no Comment file where the diff shows no one file", () => {
			showToolbar({ shown: NOTHING_SHOWN });

			expect(screen.queryByRole("button", { name: "Comment file" })).toBeNull();
		});

		it("offers no Comment file on a current file", () => {
			showToolbar({ shown: { ...MAIN_FILE, kind: "current_file" } });

			expect(screen.queryByRole("button", { name: "Comment file" })).toBeNull();
		});

		it("offers no Comment file where the diff takes none", () => {
			showToolbar({ takesComments: false });

			expect(screen.queryByRole("button", { name: "Comment file" })).toBeNull();
		});
	});

	describe("comment badge", () => {
		it("counts the file's threads by state beside its path", () => {
			showToolbar({ commentTally: { open: 2, addressed: 1 } });

			expect(
				screen.getByRole("img", {
					name: "3 review comments, 2 open and 1 addressed",
				}),
			).toBeInTheDocument();
		});
	});

	describe("Source|Rendered toggle", () => {
		it("shows the toggle when the selected file is markdown", () => {
			showToolbar({ shown: shownFile("README.md") });
			expect(
				screen.getByRole("button", { name: "Show rendered markdown" }),
			).toBeInTheDocument();
		});

		it("hides the toggle for non-markdown files", () => {
			showToolbar();
			expect(
				screen.queryByRole("button", { name: "Show rendered markdown" }),
			).toBeNull();
			expect(screen.queryByRole("button", { name: "Show source" })).toBeNull();
		});

		it("labels the toggle to return to source when already rendered", () => {
			showToolbar({
				shown: shownFile("docs/guide.markdown"),
				modes: modesWith({ render: "rendered" }),
			});
			expect(
				screen.getByRole("button", { name: "Show source" }),
			).toBeInTheDocument();
		});

		it("reports no pressed state beside the action it names", () => {
			showToolbar({
				shown: shownFile("docs/guide.markdown"),
				modes: modesWith({ render: "rendered" }),
			});

			expect(
				screen.getByRole("button", { name: "Show source" }),
			).not.toHaveAttribute("aria-pressed");
		});
	});

	describe("content-mode toggle", () => {
		it("offers the toggle for a commit diff", () => {
			showToolbar();
			expect(
				screen.getByRole("button", { name: "Show full file" }),
			).toBeInTheDocument();
		});

		it("offers no toggle in a current-file view", () => {
			showToolbar({ shown: { ...MAIN_FILE, kind: "current_file" } });
			expect(
				screen.queryByRole("button", { name: "Show full file" }),
			).toBeNull();
			expect(screen.queryByRole("button", { name: "Show hunks" })).toBeNull();
		});
	});

	describe("invisibles toggle", () => {
		it("cannot show invisible characters in rendered mode", async () => {
			showToolbar({
				shown: shownFile("README.md"),
				modes: modesWith({ render: "rendered" }),
			});

			const menu = await openMoreOptions(host);

			expect(menu.items()).toContainEqual({
				label: "Show Invisible Characters",
				enabled: false,
			});
		});

		it("can show invisible characters in source mode", async () => {
			showToolbar({
				shown: shownFile("README.md"),
				modes: modesWith({ render: "source" }),
			});

			const menu = await openMoreOptions(host);

			expect(menu.items()).toContainEqual({
				label: "Show Invisible Characters",
				enabled: true,
			});
		});
	});

	describe("file history", () => {
		it("opens the file's history", async () => {
			let opened = 0;
			showToolbar({
				fileHistory: { open: false, pending: false, press: () => opened++ },
			});

			await fireEvent.click(
				screen.getByRole("button", { name: "File history" }),
			);

			expect(opened).toBe(1);
		});

		it.each([true, false])(
			"shows whether the file's history is open (%s)",
			(open) => {
				showToolbar({ fileHistory: { open, pending: false, press: () => {} } });

				expect(
					screen.getByRole("button", { name: "File history" }),
				).toHaveAttribute("aria-pressed", String(open));
			},
		);

		it("greys the history until the file it lists is known", () => {
			showToolbar({
				fileHistory: { open: false, pending: true, press: () => {} },
			});

			expect(
				screen.getByRole("button", { name: "File history" }),
			).toBeDisabled();
		});

		it("offers no history where the diff has none to list", () => {
			showToolbar();

			expect(
				screen.queryByRole("button", { name: "File history" }),
			).not.toBeInTheDocument();
		});
	});

	describe("toggles", () => {
		it("checks the toggles that are on in the More menu", async () => {
			showToolbar({
				preferences: preferencesWith({
					ignoreWhitespace: true,
					showInvisibles: true,
				}),
			});

			const menu = await openMoreOptions(host);

			expect(
				menu.items().map(({ label }) => [label, menu.checked(label)]),
			).toEqual([
				["Wrap Lines", false],
				["Show Invisible Characters", true],
				["Ignore Whitespace Changes", true],
			]);
			expect(
				screen.getByRole("button", { name: "Side-by-side view" }),
			).not.toHaveAttribute("aria-pressed");
		});

		it("turns a toggle on from the More menu", async () => {
			const preferences = preferencesWith({});
			showToolbar({ preferences });

			const menu = await openMoreOptions(host);
			menu.choose("Ignore Whitespace Changes");

			expect(preferences.ignoreWhitespace.value).toBe(true);
		});

		it("offers no More menu where the diff shows no lines", () => {
			showToolbar({ shown: shownFile("logo.png", { is_binary: true }) });

			expect(
				screen.queryByRole("button", { name: "More view options" }),
			).not.toBeInTheDocument();
		});

		it("keeps unavailable file staging focusable and explains why", async () => {
			const asked: StagingAction[] = [];
			showToolbar({
				shown: { ...MAIN_FILE, kind: "unstaged" },
				preferences: preferencesWith({ ignoreWhitespace: true }),
				onstaging: (action) => asked.push(action),
			});

			const stage = screen.getByRole("button", { name: /Stage file/ });
			stage.focus();
			await fireEvent.click(stage);

			expect(stage).toHaveFocus();
			expect(stage).toBeDisabled();
			expect(stage).toHaveAccessibleDescription(
				"Staging is disabled while whitespace changes are ignored",
			);
			expect(asked).toEqual([]);
			expect(
				screen.getByRole("button", { name: "Discard file" }),
			).toBeEnabled();
		});

		it.each([
			["unstaged", "Stage file"],
			["staged", "Unstage file"],
		] as const)(
			"offers %s staging of a file it shows no lines for, whatever the whitespace setting",
			(kind, name) => {
				showToolbar({
					shown: {
						...shownFile("assets/logo.png", { is_binary: true }),
						kind,
					},
					preferences: preferencesWith({ ignoreWhitespace: true }),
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
			showToolbar({
				onclose: () => {
					closes += 1;
				},
			});

			await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));

			expect(closes).toBe(1);
		});
	});

	describe("file staging", () => {
		it("shows the staging tooltip again when an operation finishes", async () => {
			const tooltips = TooltipPage.untilTestEnds();
			const { rerender } = showToolbar({
				shown: { ...MAIN_FILE, kind: "unstaged" },
				staging: true,
			});
			await rerender({ staging: false });

			tooltips.hover(screen.getByRole("button", { name: "Stage file" }));

			expect(tooltips.text).toBe("Stage file");
		});

		it("still names the staging action under the pointer while one runs", async () => {
			const tooltips = TooltipPage.untilTestEnds();
			const { rerender } = showToolbar({
				shown: { ...MAIN_FILE, kind: "unstaged" },
			});
			tooltips.hover(screen.getByRole("button", { name: "Stage file" }));

			await rerender({ staging: true });

			expect(tooltips.text).toBe("Stage file");
		});

		it.each([
			{ kind: "unstaged", name: "Stage file", action: "stage" },
			{ kind: "staged", name: "Unstage file", action: "unstage" },
		] as const)(
			"acts once on a double click of $name",
			async ({ kind, name, action }) => {
				const asked: StagingAction[] = [];
				showToolbar({
					shown: { ...MAIN_FILE, kind },
					onstaging: (staged) => asked.push(staged),
				});
				const button = screen.getByRole("button", { name });

				await fireEvent.click(button, { detail: 1 });
				await fireEvent.click(button, { detail: 2 });

				expect(asked).toEqual([action]);
			},
		);
	});

	describe("in a narrow pane", () => {
		const FILE_ACTIONS = [
			{ name: "Comment file", kind: "commit" },
			{ name: "Discard file", kind: "unstaged" },
			{ name: "Stage file", kind: "unstaged" },
			{ name: "Unstage file", kind: "staged" },
		] as const;

		it.each(FILE_ACTIONS)(
			"shows $name as a labelled icon",
			({ name, kind }) => {
				showToolbar({ shown: { ...MAIN_FILE, kind } });

				const action = screen.getByRole("button", { name });
				expect(action).not.toHaveTextContent(name);
				expect(action.querySelector("svg")).not.toBeNull();
			},
		);

		it("shows no tooltip on the way back where it spells out its label", async () => {
			await showToolbarAt(1000, { backLabel: "Review" });

			expect(
				screen.getByRole("button", { name: "Review" }),
			).not.toHaveAttribute("data-tooltip");
		});

		it("draws the way back as its chevron where its label does not fit", async () => {
			await showToolbarAt(300, { backLabel: "Review" });

			expect(
				screen.getByRole("button", { name: "Review" }),
			).not.toHaveTextContent("Review");
		});
	});

	describe("way back", () => {
		it("goes back to where the diff was opened from", async () => {
			let closes = 0;
			showToolbar({
				backLabel: "Review",
				onclose: () => {
					closes += 1;
				},
			});

			await fireEvent.click(screen.getByRole("button", { name: "Review" }));

			expect(closes).toBe(1);
		});

		it("offers no way back where the diff has nothing behind it", () => {
			showToolbar();

			expect(screen.queryByRole("button", { name: "Review" })).toBeNull();
		});
	});

	describe("word wrap toggle", () => {
		it("offers word wrap when the diff font is fixed-pitch", async () => {
			stubLayout({ width: 900, height: 400 });
			showToolbar({ preferences: preferencesWith({ wordWrap: true }) });

			const menu = await openMoreOptions(host);

			expect(menu.items()).toContainEqual({
				label: "Wrap Lines",
				enabled: true,
			});
			expect(menu.checked("Wrap Lines")).toBe(true);
		});

		it("offers no word wrap when the font is not fixed-pitch", async () => {
			stubLayout({
				width: 900,
				height: 400,
				measure: wideLetterW(1200),
			});
			showToolbar({ preferences: preferencesWith({ wordWrap: true }) });

			const menu = await openMoreOptions(host);

			expect(menu.items()).toContainEqual({
				label: "Wrap Lines",
				enabled: false,
			});
			expect(menu.checked("Wrap Lines")).toBe(false);
		});

		it("offers no word wrap once the font chosen is not fixed-pitch", async () => {
			stubLayout({
				width: 900,
				height: 400,
				measure: onceChosen("monospace", wideLetterW(1200)),
			});
			showToolbar();

			await drawPageIn({ monospace: "Proportional" });

			const menu = await openMoreOptions(host);
			expect(menu.items()).toContainEqual({
				label: "Wrap Lines",
				enabled: false,
			});
		});
	});

	describe("rendered markdown", () => {
		it("leaves the layout toggle enabled for a rendered markdown file", () => {
			showToolbar({
				shown: shownFile("README.md"),
				modes: modesWith({ render: "rendered" }),
			});

			expect(
				screen.getByRole("button", { name: "Side-by-side view" }),
			).toBeEnabled();
		});
	});

	describe("file header", () => {
		const RENAMED = shownFile("review/new.ts", {
			old_path: "review/old.ts",
			status: "Renamed",
		});

		it("shows both full paths for a rename with Full Path selected", () => {
			showToolbar(
				{ shown: RENAMED },
				new Map([[FILE_LABEL_STYLE, { current: "full-path" }]]),
			);

			const title = "review/old.ts → review/new.ts";
			expect(getByTooltip(document.body, title).textContent?.trim()).toBe(
				title,
			);
			expect(screen.getByTestId("diff-path")).toHaveAttribute(
				"data-path",
				"review/new.ts",
			);
		});

		it("marks the file with its status letter", () => {
			showToolbar({ shown: shownFile("src/main.rs", { status: "New" }) });
			expect(getByTooltip(document.body, "Added")).toHaveTextContent("A");
		});

		it("offers both exact paths for a rename and identifies its destination", () => {
			showToolbar({ shown: RENAMED });

			const label = getByTooltip(
				document.body,
				"review/old.ts → review/new.ts",
			);
			expect(label).toHaveTextContent(/^old\.ts → new\.ts review$/);
			expect(screen.getByTestId("diff-path")).toHaveAttribute(
				"data-path",
				"review/new.ts",
			);
		});

		it("offers the exact path while leading with the filename", () => {
			showToolbar();

			expect(getByTooltip(document.body, "src/main.rs")).toHaveTextContent(
				/^main\.rs src$/,
			);
			expect(screen.getByTestId("diff-path")).toHaveAttribute(
				"data-path",
				"src/main.rs",
			);
		});

		it("shows no badge until a file is selected", () => {
			showToolbar({ shown: NOTHING_SHOWN });
			expect(screen.queryByTestId("status-letter")).toBeNull();
		});
	});
});
