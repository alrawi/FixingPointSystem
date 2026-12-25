// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"errors"
)

func (a *app) modulePack([]string) error { return errors.New("not yet") }

func (a *app) moduleInstall(context.Context, []string) error { return errors.New("not yet") }
