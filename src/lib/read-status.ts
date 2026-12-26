export type ReadStatus =
	| { readonly status: "loading" }
	| { readonly status: "ready" }
	| { readonly status: "failed"; readonly message: string };

export function failureOf(read: ReadStatus | undefined): string | null {
	return read?.status === "failed" ? read.message : null;
}
