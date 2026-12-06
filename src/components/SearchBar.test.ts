import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import SearchBar from "./SearchBar.svelte";
import "../__tests__/helpers/tauri-mock";

function barOf(field: HTMLElement): Element {
	const bar = field.closest("search");
	if (!bar) throw new Error("the field sits in no search bar");
	return bar;
}

describe("SearchBar", () => {
	const defaultProps = {
		query: "",
		currentIndex: 0,
		totalMatches: 0,
		searching: false,
		onquerychange: vi.fn(),
		onnext: vi.fn(),
		onprev: vi.fn(),
		onclose: vi.fn(),
	};

	it("renders input with placeholder", () => {
		render(SearchBar, { props: defaultProps });
		expect(screen.getByPlaceholderText(/Search commits/)).toBeInTheDocument();
	});

	it("shows match count when query has matches", () => {
		render(SearchBar, {
			props: {
				...defaultProps,
				query: "fix",
				totalMatches: 5,
				currentIndex: 2,
			},
		});
		expect(screen.getByText("3 of 5")).toBeInTheDocument();
	});

	it("shows '0 matches' when query has no results", () => {
		render(SearchBar, {
			props: { ...defaultProps, query: "xyz", totalMatches: 0 },
		});
		expect(screen.getByText("0 matches")).toBeInTheDocument();
	});

	it("shows no count while the query's answer is pending", () => {
		render(SearchBar, {
			props: { ...defaultProps, query: "xyz", searching: true },
		});

		expect(screen.queryByText("0 matches")).toBeNull();
	});

	it("hides match count when query empty", () => {
		render(SearchBar, {
			props: { ...defaultProps, query: "" },
		});
		expect(screen.queryByText("0 matches")).toBeNull();
		expect(screen.queryByText(/of/)).toBeNull();
	});

	it("calls onquerychange when typing", async () => {
		const onquerychange = vi.fn();
		render(SearchBar, {
			props: { ...defaultProps, onquerychange },
		});
		const input = screen.getByPlaceholderText(/Search commits/);
		await fireEvent.input(input, { target: { value: "hello" } });
		expect(onquerychange).toHaveBeenCalled();
	});

	it("calls onnext on Enter", async () => {
		const onnext = vi.fn();
		render(SearchBar, {
			props: { ...defaultProps, onnext },
		});
		const input = screen.getByPlaceholderText(/Search commits/);
		await fireEvent.keyDown(input, { key: "Enter" });
		expect(onnext).toHaveBeenCalled();
	});

	it("calls onprev on Shift+Enter", async () => {
		const onprev = vi.fn();
		render(SearchBar, {
			props: { ...defaultProps, onprev },
		});
		const input = screen.getByPlaceholderText(/Search commits/);
		await fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
		expect(onprev).toHaveBeenCalled();
	});

	it("calls onclose on Escape", async () => {
		const onclose = vi.fn();
		render(SearchBar, {
			props: { ...defaultProps, onclose },
		});
		const input = screen.getByPlaceholderText(/Search commits/);
		await fireEvent.keyDown(input, { key: "Escape" });
		expect(onclose).toHaveBeenCalled();
	});

	it("closes on Escape from a finder button", async () => {
		const onclose = vi.fn();
		render(SearchBar, { props: { ...defaultProps, onclose } });
		const close = screen.getByRole("button", { name: "Close search" });
		close.focus();
		expect(await fireEvent.keyDown(close, { key: "Escape" })).toBe(false);
		expect(onclose).toHaveBeenCalledOnce();
	});

	it("keeps Close available when there are no matches to step through", () => {
		render(SearchBar, { props: defaultProps });
		expect(
			screen.getByRole("button", { name: "Previous match" }),
		).toBeDisabled();
		expect(screen.getByRole("button", { name: "Next match" })).toBeDisabled();
		expect(screen.getByRole("button", { name: "Close search" })).toBeEnabled();
	});

	it("floats on a Popover bar, the frame of its field", () => {
		render(SearchBar, { props: defaultProps });

		const frame = barOf(
			screen.getByPlaceholderText(/Search commits/),
		).firstElementChild;

		expect(frame).toHaveClass("popover-bar");
	});

	describe("inline, as the frame of its field", () => {
		beforeEach(() => {
			document.documentElement.style.setProperty(
				"--color-border-control",
				"rgb(4, 5, 6)",
			);
		});

		afterEach(() => {
			document.documentElement.style.removeProperty("--color-border-control");
		});

		it("steps its edge up to a control's while its field has the focus, and draws no ring", () => {
			render(SearchBar, { props: { ...defaultProps, inline: true } });

			const field = screen.getByPlaceholderText(/Search commits/);
			field.focus();

			const bar = getComputedStyle(barOf(field));
			expect(bar.borderColor).toBe("rgb(4, 5, 6)");
			expect(bar.outlineStyle).not.toBe("solid");
		});

		it("rests its edge once the focus leaves", () => {
			render(SearchBar, { props: { ...defaultProps, inline: true } });
			const field = screen.getByPlaceholderText(/Search commits/);
			field.focus();

			field.blur();

			expect(getComputedStyle(barOf(field)).borderColor).not.toBe(
				"rgb(4, 5, 6)",
			);
		});
	});
});
