// SPDX-License-Identifier: GPL-3.0-only

//go:build !(linux && amd64)

package fpscli

import "errors"

func exchange(string, string) error { return errors.ErrUnsupported }
