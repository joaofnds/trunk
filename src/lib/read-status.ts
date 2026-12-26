export type ReadStatus =
	| { readonly status: "loading" }
	| { readonly status: "ready" }
	| { readonly status: "failed"; readonly message: string };

export const READY: ReadStatus = { status: "ready" };
export const LOADING: ReadStatus = { status: "loading" };

export function failedWith(message: string): ReadStatus {
	return { status: "failed", message };
}

export function failureOf(read: ReadStatus | undefined): string | null {
	return read?.status === "failed" ? read.message : null;
}
