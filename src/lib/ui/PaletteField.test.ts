import { fireEvent, render, screen } from "@testing-library/svelte";
import { type ComponentProps, createRawSnippet } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { ListSearch } from "../list-search.svelte.js";
import PaletteField from "./PaletteField.svelte";

describe(PaletteField, () => {
	let search: ListSearch;
	let props: ComponentProps<typeof PaletteField>;

	beforeEach(() => {
		search = new ListSearch(() => {});
		props = {
			"aria-label": "Search files",
			search,
			list: { id: "files", open: true, active: "files-3" },
			onkeydown: () => {},
		};
	});

	it("types into the search, which goes back to its best match", async () => {
		search.marked = 3;
		render(PaletteField, { props });

		await fireEvent.input(screen.getByRole("combobox"), {
			target: { value: "shop" },
		});

		expect(search.text).toBe("shop");
		expect(search.marked).toBe(0);
	});

	it("names the list it searches and the entry marked there", () => {
		render(PaletteField, { props });

		const field = screen.getByRole("combobox", { name: "Search files" });
		expect(field).toHaveAttribute("aria-expanded", "true");
		expect(field).toHaveAttribute("aria-controls", "files");
		expect(field).toHaveAttribute("aria-activedescendant", "files-3");
	});

	it("names no list while none is open", () => {
		render(PaletteField, {
			props: {
				...props,
				list: { id: "files", open: false, active: undefined },
			},
		});

		const field = screen.getByRole("combobox");
		expect(field).toHaveAttribute("aria-expanded", "false");
		expect(field).not.toHaveAttribute("aria-controls");
		expect(field).not.toHaveAttribute("aria-activedescendant");
	});

	it("lays the controls it is given before and after the text", () => {
		const { container } = render(PaletteField, {
			props: {
				...props,
				leading: createRawSnippet(() => ({
					render: () => "<button>Back</button>",
				})),
				trailing: createRawSnippet(() => ({
					render: () => "<button>Show hidden folders</button>",
				})),
			},
		});

		const controls = container.querySelectorAll("button, input");
		expect(Array.from(controls)).toEqual([
			screen.getByRole("button", { name: "Back" }),
			screen.getByRole("combobox"),
			screen.getByRole("button", { name: "Show hidden folders" }),
		]);
	});

	it("sits on the raised surface and draws no ring", () => {
		render(PaletteField, { props });

		expect(screen.getByRole("combobox")).toHaveClass(
			"bg-surface-raised",
			"focus:outline-hidden",
		);
	});

	it("keeps the Enter that confirms a composed word from the list", async () => {
		const heard: string[] = [];
		render(PaletteField, {
			props: { ...props, onkeydown: ({ key }) => heard.push(key) },
		});
		const field = screen.getByRole("combobox");

		await fireEvent.keyDown(field, { key: "Enter", isComposing: true });
		await fireEvent.keyDown(field, { key: "ArrowDown" });

		expect(heard).toEqual(["ArrowDown"]);
	});
});
