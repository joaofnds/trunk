import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import {
	CreditedCode,
	clickCode,
} from "../../__tests__/helpers/credited-code.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import {
	fullFileProps,
	modifiedFile,
} from "../../__tests__/helpers/full-file-props.js";
import {
	restoreLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { describeLineCredit } from "../../__tests__/helpers/line-credit-behavior.js";
import { noAuthors } from "../../__tests__/helpers/plain-layout.js";
import {
	drawTextAt,
	forgetTextBoxes,
} from "../../__tests__/helpers/text-layout.js";
import type { DiffSides } from "../../lib/files/diff-sides.js";
import { BlameColumn } from "../../lib/history/blame-column.svelte.js";
import type { LineAuthor } from "../../lib/history/line-author.js";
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
		render(FullFileView, {
			props: fullFileProps({ authors: { ...noAuthors, blame } }),
			context: clockContext(),
		});

		expect(screen.getAllByText("Bo Chen")).toHaveLength(1);
		expect(screen.getAllByText("Ana Lima")).toHaveLength(3);
	});

	it("shows the change a run names", async () => {
		const opened: LineAuthor[] = [];
		render(FullFileView, {
			props: fullFileProps({
				authors: {
					...noAuthors,
					blame,
					open: (author) => opened.push(author),
				},
			}),
			context: clockContext(),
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
			for (const line of [11, 12, 13]) {
				authors.seedAt(UNSTAGED.after, line, UNSTAGED_CHANGE);
			}
			unstaged = new BlameColumn({
				authors,
				sides: () => UNSTAGED,
				ignoreWhitespace: () => false,
			});
			await unstaged.open(modifiedFile);
		});

		it("names a run the unstaged change wrote by that change alone", () => {
			render(FullFileView, {
				props: fullFileProps({ authors: { ...noAuthors, blame: unstaged } }),
				context: clockContext(),
			});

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
			render(FullFileView, {
				props: fullFileProps({ authors: { ...noAuthors, blame: filtered } }),
				context: clockContext(),
			});

			expect(screen.getAllByText("Filtered file")).toHaveLength(2);
		});

		it("offers nothing to open on a run no commit holds yet", () => {
			render(FullFileView, {
				props: fullFileProps({ authors: { ...noAuthors, blame: unstaged } }),
				context: clockContext(),
			});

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

		render(FullFileView, {
			props: fullFileProps({ authors: { ...noAuthors, blame: skipping } }),
			context: clockContext(),
		});

		expect(document.querySelectorAll(".lucide-eye-off")).toHaveLength(4);
	});

	it("draws no column once it closes", async () => {
		render(FullFileView, {
			props: fullFileProps({ authors: { ...noAuthors, blame } }),
			context: clockContext(),
		});

		blame.close();
		await tick();

		expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
	});
});

describe(FullFileView, () => {
	describeLineCredit((props) =>
		render(FullFileView, {
			props: fullFileProps(props),
			context: clockContext(),
		}),
	);

	it("marks a credit that passed over an ignored commit", async () => {
		const code = CreditedCode.untilTestEnds();
		code.authors.seed(11, {
			...aLineAuthor("Ana Lima"),
			credit: "passed_over_ignored",
		});
		render(FullFileView, {
			props: fullFileProps({ authors: code.shown }),
			context: clockContext(),
		});

		await clickCode(screen.getByText("added one"));

		expect(document.querySelector(".lucide-eye-off")).toBeInTheDocument();
	});
});
