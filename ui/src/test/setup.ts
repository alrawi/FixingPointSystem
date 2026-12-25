// SPDX-License-Identifier: GPL-3.0-only

import { cleanup, configure } from "@testing-library/react";
import { afterEach } from "vitest";

// A shared CI runner can take seconds for what takes milliseconds here. A test
// that waits for the right thing passes at once, so the limits cost nothing.
configure({ asyncUtilTimeout: 5_000 });

afterEach(() => {
  // Node environment tests, such as the mock contract tests, have no DOM.
  if (typeof window === "undefined") return;
  cleanup();
  window.sessionStorage.clear();
  window.history.replaceState(null, "", "/");
});
