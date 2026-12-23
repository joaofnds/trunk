import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import {
	fullFileProps,
	modifiedFile,
} from "../../__tests__/helpers/full-file-props.js";
import { restoreLayout, stubLayout } from "../../__tests__/helpers/layout-stub";
import {
	drawTextAt,
	forgetTextBoxes,
} from "../../__tests__/helpers/text-layout.js";
import { BlameColumn } from "../../lib/blame-column.svelte.js";
import type { DiffSides } from "../../lib/diff-sides.js";
import type { LineAuthor } from "../../lib/line-author.js";
import { LineCredit } from "../../lib/line-credit.svelte.js";
import FullFileView from "./FullFileView.svelte";

beforeEach(() => stubLayout({ width: 900, height: 400 }));
afterEach(restoreLayout);

describe("FullFileView blame column", () => {
	const BEFORE = "decade0000000000000000000000000000000000";
	const AFTER = "c0ffee0000000000000000000000000000000000";
	const SIDES: DiffSides = {
		before: { type: "commit", oid: BEFORE },
		after: { type: "commit", oid: AFTER },
	};
	const ANA = {
		...aLineAuthor("Ana Lima"),
		commit: "a1a1000000000000000000000000000000000000",
	};
	const BO = {
		...aLineAuthor("Bo Chen"),
		commit: "b0b0000000000000000000000000000000000000",
	};
	const RUN = /^Show where these lines last changed\./;
	let blame: BlameColumn;

	beforeEach(async () => {
		const authors = new FakeLineAuthors();
		authors.seedAt(SIDES.before, 10, BO);
		authors.seedAt(SIDES.before, 11, ANA);
		authors.seedAt(SIDES.after, 10, BO);
		authors.seedAt(SIDES.after, 11, ANA);
		authors.seedAt(SIDES.after, 12, ANA);
		authors.seedAt(SIDES.after, 13, ANA);
		blame = new BlameColumn({
			authors,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
		});
		await blame.open(modifiedFile);
		drawTextAt([]);
	});
	afterEach(forgetTextBoxes);

	it("names who last changed a run once, at its first line", () => {
		render(FullFileView, { props: fullFileProps({ blame }) });

		expect(screen.getAllByText("Bo Chen")).toHaveLength(1);
		expect(screen.getAllByText("Ana Lima")).toHaveLength(3);
	});

	it("shows the change a run names", async () => {
		const opened: LineAuthor[] = [];
		render(FullFileView, {
			props: fullFileProps({
				blame,
				onopencredit: (author: LineAuthor) => opened.push(author),
			}),
		});

		const [first] = screen.getAllByRole("button", { name: RUN });
		await fireEvent.click(first);

		expect(opened).toEqual([BO]);
	});

	describe("in the unstaged diff", () => {
		const UNSTAGED_CHANGE = { commit: null, change: "unstaged" } as const;
		const UNSTAGED: DiffSides = {
			before: { type: "index" },
			after: { type: "workingTree" },
		};
		let unstaged: BlameColumn;

		beforeEach(async () => {
			const authors = new FakeLineAuthors();
			authors.seedAt(UNSTAGED.before, 10, BO);
			authors.seedAt(UNSTAGED.before, 11, ANA);
			authors.seedAt(UNSTAGED.after, 10, BO);
			for (const line of [11, 12, 13])
				authors.seedAt(UNSTAGED.after, line, UNSTAGED_CHANGE);
			unstaged = new BlameColumn({
				authors,
				sides: () => UNSTAGED,
				ignoreWhitespace: () => false,
			});
			await unstaged.open(modifiedFile);
		});

		it("names a run the unstaged change wrote by that change alone", () => {
			render(FullFileView, { props: fullFileProps({ blame: unstaged }) });

			const [run] = screen.getAllByText("Unstaged");
			expect(run.parentElement).toHaveTextContent(/^Unstaged$/);
		});

		it("says why beside the runs of a side no line of which can be credited", async () => {
			const authors = new FakeLineAuthors();
			authors.seedAt(UNSTAGED.before, 10, BO);
			authors.seedAt(UNSTAGED.before, 11, ANA);
			authors.refuse(UNSTAGED.after, "filterDriver");
			const filtered = new BlameColumn({
				authors,
				sides: () => UNSTAGED,
				ignoreWhitespace: () => false,
			});
			await filtered.open(modifiedFile);
			render(FullFileView, { props: fullFileProps({ blame: filtered }) });

			expect(screen.getAllByText("Filtered file")).toHaveLength(2);
		});

		it("offers nothing to open on a run no commit holds yet", () => {
			render(FullFileView, { props: fullFileProps({ blame: unstaged }) });

			expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(2);
		});
	});

	it("marks each line whose credit passed over an ignored commit", async () => {
		const passedOver: LineAuthor = { ...ANA, credit: "passed_over_ignored" };
		const authors = new FakeLineAuthors();
		authors.seedAt(SIDES.before, 10, BO);
		authors.seedAt(SIDES.before, 11, passedOver);
		authors.seedAt(SIDES.after, 10, BO);
		authors.seedAt(SIDES.after, 11, passedOver);
		authors.seedAt(SIDES.after, 12, passedOver);
		authors.seedAt(SIDES.after, 13, passedOver);
		const skipping = new BlameColumn({
			authors,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
		});
		await skipping.open(modifiedFile);

		render(FullFileView, { props: fullFileProps({ blame: skipping }) });

		expect(document.querySelectorAll(".lucide-eye-off")).toHaveLength(4);
	});

	it("draws no column once it closes", async () => {
		render(FullFileView, { props: fullFileProps({ blame }) });

		blame.close();
		await tick();

		expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
	});
});

describe("FullFileView line credit", () => {
	const SIDES: DiffSides = {
		before: { type: "commit", oid: "decade0000000000000000000000000000000000" },
		after: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
	};
	const ANA = /^Show where this line last changed\. Ana Lima/;
	const BO = /^Show where this line last changed\. Bo Chen/;
	let authors: FakeLineAuthors;
	let credit: LineCredit;

	beforeEach(() => {
		authors = new FakeLineAuthors();
		authors.seed(11, aLineAuthor("Ana Lima"));
		authors.seed(12, aLineAuthor("Bo Chen"));
		credit = new LineCredit({
			authors,
			enabled: () => true,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
			capacity: 10,
			leaveListsOut: () => {},
		});
		drawTextAt([]);
	});
	afterEach(forgetTextBoxes);

	it("credits the line the reader clicks", async () => {
		render(FullFileView, { props: fullFileProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		expect(
			await screen.findByRole("button", { name: ANA }),
		).toBeInTheDocument();
	});

	it("shows the file before the change its credit names", async () => {
		const edited = aLineAuthor("Ana Lima", {
			commit: "fade000000000000000000000000000000000000",
			path: "src/backoff.ts",
		});
		authors.seed(11, edited);
		const shown: LineAuthor[] = [];
		render(FullFileView, {
			props: fullFileProps({
				credit,
				onopenbefore: (author: LineAuthor) => shown.push(author),
			}),
		});
		await fireEvent.click(screen.getByText("added one"));

		await fireEvent.click(
			await screen.findByRole("button", {
				name: "Show the file before this change",
			}),
		);

		expect(shown).toEqual([edited]);
	});

	it("marks a credit that passed over an ignored commit", async () => {
		authors.seed(11, {
			...aLineAuthor("Ana Lima"),
			credit: "passed_over_ignored",
		});
		render(FullFileView, { props: fullFileProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		await screen.findByRole("button", { name: ANA });
		expect(document.querySelector(".lucide-eye-off")).toBeInTheDocument();
	});

	it("credits the line the pointer moves onto", async () => {
		render(FullFileView, {
			props: fullFileProps({ credit }),
		});

		await fireEvent.mouseMove(screen.getByText("added one"), { clientX: 1 });

		expect(
			await screen.findByRole("button", { name: ANA }),
		).toBeInTheDocument();
	});

	it("moves the credit to the next line on Down", async () => {
		render(FullFileView, { props: fullFileProps({ credit }) });
		await fireEvent.click(screen.getByText("added one"));

		await fireEvent.keyDown(screen.getByRole("textbox", { name: "Code" }), {
			key: "ArrowDown",
		});

		expect(await screen.findByRole("button", { name: BO })).toBeInTheDocument();
	});

	it("opens the commit that last changed the line on Enter", async () => {
		const opened: LineAuthor[] = [];
		render(FullFileView, {
			props: fullFileProps({
				credit,
				onopencredit: (author: LineAuthor) => opened.push(author),
			}),
		});
		await fireEvent.click(screen.getByText("added one"));
		await screen.findByRole("button", { name: ANA });

		await fireEvent.keyDown(screen.getByRole("textbox", { name: "Code" }), {
			key: "Enter",
		});

		expect(opened).toEqual([aLineAuthor("Ana Lima")]);
	});

	it("gives the code no stop in the Tab order while the credit is off", () => {
		const off = new LineCredit({
			authors: new FakeLineAuthors(),
			enabled: () => false,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
			capacity: 10,
			leaveListsOut: () => {},
		});
		render(FullFileView, { props: fullFileProps({ credit: off }) });

		expect(screen.queryByRole("textbox", { name: "Code" })).toBeNull();
	});
});
