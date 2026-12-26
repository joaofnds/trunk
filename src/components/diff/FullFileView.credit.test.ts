import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	CreditedCode,
	clickCode,
} from "../../__tests__/helpers/diff/credited-code.js";
import { describeLineCredit } from "../../__tests__/helpers/diff/line-credit-behavior.js";
import { showBlame } from "../../__tests__/helpers/diff/shown-blame.js";
import { showFullFile } from "../../__tests__/helpers/diff/shown-full-file.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import type { DiffSides } from "../../lib/files/diff-sides.js";
import FullFileView from "./FullFileView.svelte";

const COMMIT: DiffSides = {
	before: { type: "commit", oid: "decade0000000000000000000000000000000000" },
	after: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
};
const UNSTAGED: DiffSides = {
	before: { type: "index" },
	after: { type: "workingTree" },
};
const ANA = {
	...aLineAuthor("Ana Lima"),
	commit: "a1a1000000000000000000000000000000000000",
};
const BO = {
	...aLineAuthor("Bo Chen"),
	commit: "b0b0000000000000000000000000000000000000",
};
const UNCOMMITTED = { commit: null, change: "unstaged" } as const;
const RUN = /^Show where these lines last changed\./;

beforeEach(() => stubLayout({ width: 900, height: 400 }));

describe(FullFileView, () => {
	describe("the blame column", () => {
		let authors: FakeLineAuthors;

		beforeEach(() => {
			authors = new FakeLineAuthors();
			authors.seedLines(COMMIT.before, 10, [BO, ANA]);
			authors.seedLines(COMMIT.after, 10, [BO, ANA, ANA, ANA]);
			authors.seedLines(UNSTAGED.before, 10, [BO, ANA]);
			authors.seedLines(UNSTAGED.after, 10, [
				BO,
				UNCOMMITTED,
				UNCOMMITTED,
				UNCOMMITTED,
			]);
		});

		it("names who last changed a run once, at its first line", async () => {
			await showBlame(authors, COMMIT);

			expect(screen.getAllByText("Bo Chen")).toHaveLength(1);
			expect(screen.getAllByText("Ana Lima")).toHaveLength(3);
		});

		it("shows the change a run names", async () => {
			const { opened } = await showBlame(authors, COMMIT);
			const [first] = screen.getAllByRole("button", { name: RUN });

			await fireEvent.click(first);

			expect(opened).toEqual([BO]);
		});

		it("marks each line whose credit passed over an ignored commit", async () => {
			const passedOver = { ...ANA, credit: "passed_over_ignored" } as const;
			authors.seedLines(COMMIT.before, 11, [passedOver]);
			authors.seedLines(COMMIT.after, 11, [passedOver, passedOver, passedOver]);

			await showBlame(authors, COMMIT);

			expect(document.querySelectorAll(".lucide-eye-off")).toHaveLength(4);
		});

		it("goes once it closes", async () => {
			const { blame } = await showBlame(authors, COMMIT);

			blame.close();
			await tick();

			expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
		});

		it("names a run the unstaged change wrote by that change alone", async () => {
			await showBlame(authors, UNSTAGED);

			const [run] = screen.getAllByText("Unstaged");
			expect(run.parentElement).toHaveTextContent(/^Unstaged$/);
		});

		it("offers nothing to open on a run no commit holds yet", async () => {
			await showBlame(authors, UNSTAGED);

			expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(2);
		});

		it("says why beside the runs of a side no line of which can be credited", async () => {
			authors.refuse(UNSTAGED.after, "filterDriver");

			await showBlame(authors, UNSTAGED);

			expect(screen.getAllByText("Filtered file")).toHaveLength(2);
		});
	});

	describeLineCredit(showFullFile);

	it("marks a credit that passed over an ignored commit", async () => {
		const code = CreditedCode.turnedOn();
		code.authors.seed(11, {
			...aLineAuthor("Ana Lima"),
			credit: "passed_over_ignored",
		});
		showFullFile({ authors: code.shown });

		await clickCode(screen.getByText("added one"));

		expect(document.querySelector(".lucide-eye-off")).toBeInTheDocument();
	});
});
