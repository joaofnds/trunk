import "@testing-library/jest-dom/vitest";
import { configure } from "@testing-library/svelte";
import { beforeEach } from "vitest";
import { dismissToasts } from "./src/__tests__/helpers/dismiss-toasts.js";
import { fillInPlatform } from "./src/__tests__/helpers/fill-in-platform.js";

// A `findBy` or `waitFor` gives up after this long. The library's 1 s let a
// machine busy with other work fail a RepoView mount that takes 250 ms at rest.
// It stays under Vitest's own test timeout, so a query that fails still reports
// what it looked for.
configure({ asyncUtilTimeout: 4000 });

fillInPlatform();

// The window keeps one list of toasts, which outlives the test that showed them.
beforeEach(dismissToasts);
