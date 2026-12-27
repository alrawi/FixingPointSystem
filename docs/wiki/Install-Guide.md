# Install guide with pictures

This guide takes you from the download to a first test and its report, one step at a time. You need no knowledge of networks or programming for it. Every step has the command to type and a picture of what you should see.

| Part | What you have at the end | Time | Administrator rights |
|---|---|---|---|
| [Part 1: try it](#part-1-try-it) | The program runs, and a first test passed | 5 minutes | No |
| [Part 2: use it in the browser](#part-2-use-it-in-the-browser) | Your own test, started with the mouse, and its report | 5 minutes | No |
| [Part 3: keep it on the computer](#part-3-keep-it-on-the-computer) | It starts by itself with the computer | 5 minutes | Yes |

Part 1 and part 2 change nothing outside your own home directory, so you can stop there and [remove everything](#remove-it) at any time.

> **Test only what is yours.** The program makes a lot of network traffic. The tests in this guide stay inside your computer. Later, use it only on networks and devices that you own or have written permission to test.

## Before you start

You need a computer with **Linux on an Intel or AMD processor** (x86_64), and Linux kernel 6.3 or newer. We test with **Ubuntu 24.04**, so choose that if you can.

- **Windows or Mac:** the program does not run there directly. Use a separate computer or a virtual machine with Ubuntu 24.04. For a Mac with an Apple processor use a separate computer, because its virtual machines have the wrong kind of processor. We have not tested the Windows Subsystem for Linux.
- **A terminal** is the window where you type commands. On Ubuntu, press `Ctrl`+`Alt`+`T`. Type or paste a command and press `Enter`. To paste into the terminal, press `Ctrl`+`Shift`+`V`.

Check your computer:

```bash
uname -sr; uname -m
```

![A terminal with the kernel version 6.18 and the processor type x86_64](images/install/terminal-check.png)

The first number must be **6.3 or higher**, and the last line must be **x86_64**. The rest of your first line looks different, and that is fine.

## Part 1: try it

### Step 1: download

Open the [newest release](https://github.com/alrawi/FixingPointSystem/releases/latest) in your browser and scroll down to **Assets**. Click **`fixingpoint-linux-x86_64.tar.gz`** (1). It is the only file you need.

![The list of files of the release, with fixingpoint-linux-x86_64.tar.gz marked](images/install/download.png)

On a computer without a browser, this command does the same:

```bash
mkdir -p ~/Downloads && cd ~/Downloads
wget -O fixingpoint-linux-x86_64.tar.gz https://github.com/alrawi/FixingPointSystem/releases/latest/download/fixingpoint-linux-x86_64.tar.gz
```

### Step 2: unpack

Open a terminal and type these commands, one after the other:

```bash
cd ~/Downloads
tar -xzf fixingpoint-linux-x86_64.tar.gz
cd fixingpoint
ls
```

![A terminal after unpacking, with the files of the directory fixingpoint](images/install/terminal-unpack.png)

You are now in the directory `fixingpoint`. **The commands of part 1 work only in this directory.** When you open a new terminal, first type `cd ~/Downloads/fixingpoint`.

### Step 3: start it

```bash
./fps up
```

The `./` in front is needed: it means "the program in this directory".

![The answer of fps up, with the address of the web UI](images/install/terminal-up.png)

The program now runs in the background, also when you close the terminal.

### Step 4: run the first test

```bash
./fps demo
```

This plays 100 web page downloads a second for 10 seconds, all inside your computer.

![The answer of fps demo, with the line Verdict: passed](images/install/terminal-demo.png)

**`Verdict:  passed` means that your install works.** The number of sessions can be a little different on your computer.

### Step 5: open the report

The test wrote the file `report.html` into the directory `fixingpoint`. Open it with a double click in your file manager.

![The report of the test, with the verdict pass and the totals](images/install/report-file.png)

The green box at the top is the result. The table **Criteria** shows the rule that decided it: no session may fail.

## Part 2: use it in the browser

### Step 1: get your password

The web page asks for a **token**. That is a long password, which the program made for you. Show it:

```bash
./fps token
```

![The answer of fps token](images/install/terminal-token.png)

Mark the long line with the mouse and copy it with `Ctrl`+`Shift`+`C`. In the picture the token is replaced by a note. Share yours with nobody.

### Step 2: sign in

Open **<http://127.0.0.1:8443/>** in the browser of the same computer. Paste the token into the field (1) and click **Sign in** (2).

![The sign in page](images/install/web-sign-in.png)

The first page shows what your install holds. The **agent** is the part that makes the traffic. Its line must say `online` (1).

![The first page, with the agent local, state online](images/install/web-home.png)

*The computer has no screen, or you work from another one?* See [Open the web page from another computer](#open-the-web-page-from-another-computer).

### Step 3: make a test

Click **Configurations** (1) and then **New configuration** (2). A configuration is the description of a test.

![The page Configurations](images/install/web-configurations.png)

The page is already filled in with a small test that works. Give it a name (1), such as `my_first_test`, and click **Save as new** (2). You can leave everything else as it is.

![The page New configuration](images/install/web-new-configuration.png)

A new line appears. Click **Run this configuration** (1).

![The line with the link Run this configuration](images/install/web-saved.png)

### Step 4: start it

Your test is already chosen (1). Check that the box next to **local** is ticked (2), and click **Start run** (3).

![The page Runs, ready to start](images/install/web-start-run.png)

### Step 5: watch it

The page changes every second while the state is `running` (1). **Sessions succeeded** grows, and **Sessions failed** stays at 0. The test ends by itself after 20 seconds.

![The page of a run while it is running](images/install/web-live.png)

> "Concurrent sessions" is often 0, because each of these sessions takes only about a thousandth of a second. This version does not measure the response time, and the page says so.

### Step 6: read the result

When the state is `completed`, click **Report** at the top of the page.

![The report of the run, with the verdict Passed](images/install/web-report.png)

**Verdict** (1) is the result, and **Criteria** says why. You find all your runs again under **Runs**.

> **Did a test of your own fail with "failed sessions were still running when the test ended"?** Some traffic takes longer than the 30 seconds that a test waits at its end. Open the test, raise **Time to finish in seconds** in the Load section, and start it again.

### The response time (from 1.2)

The page of a run, while it runs and after it, and the report show how long your clients waited for an answer. The clock starts when a client sends a request and stops when it has the whole answer. The client's own pauses do not count.

- **p50, p90, p99**: half, 90 %, and 99 % of the answered requests took at most this long, in milliseconds.
- **Answered**: the share of the requests that got their answer.

Only answered requests count. A stalled device can hold back or drop requests without raising these numbers, so check Answered too. The numbers cover the run from its start, so a short stall late in a long run hardly moves them.

To make it a condition of the test, add a pass rule on `sessions.response_time.p99`. The value is in microseconds, so 50000 means 50 ms. A run in which no request was answered does not pass the rule. When a test mixes applications, name the one you mean with `where: {application: http1}`, because a long session such as a call counts hundreds of requests and would hide the others.

### Stop and start again

```bash
./fps down
```

This stops the program and keeps your tests and reports. `./fps up` starts it again, and `./fps status` shows whether it runs. After a restart of the computer you start it again by hand. If you do not want that, go on with part 3.

## Part 3: keep it on the computer

This installs the program for the whole computer, as two services that start with it. You need administrator rights (`sudo`), and a system with systemd, such as Ubuntu 24.04. No other system is tested.

### Step 1: stop the trial

```bash
cd ~/Downloads/fixingpoint
./fps down
```

The permanent install starts empty: your tests from part 2 stay in the trial. To keep one, copy its text from the field **YAML** before you stop, and paste it into a new configuration later.

### Step 2: look first, if you like

This prints every step and changes nothing:

```bash
sudo ./fps setup --operator "$USER" --dry-run
```

Linux may ask for your password. You see nothing while you type it, and that is normal.

### Step 3: install

```bash
sudo ./fps setup --operator "$USER"
```

![The answer of fps setup, with the line is installed and running](images/install/terminal-setup.png)

`--operator "$USER"` lets you use the program without `sudo`. **Log out of the computer and in again now**, because Linux applies that only to a new login.

### Step 4: check it

From now on the command is `fps`, without the `./`, and it works in every directory:

```bash
fps status
```

![The answer of fps status, with controller and agent running](images/install/terminal-status.png)

Both lines must say `running`, and `local` must be `online`. It is the same after you restart the computer. Run the first test again with `fps demo`, and get the password for the web page with `fps token`. It is a new one, so the token of the trial no longer works.

Keep the directory `~/Downloads/fixingpoint`. You may need it for a repair.

> **Was the computer off or asleep?** `local` comes back by itself. Give it a minute. After more than 30 days it can stay offline. These commands repair it and keep your tests and reports:
>
> ```bash
> cd ~/Downloads/fixingpoint
> sudo ./fps setup --operator "$USER"
> ```
>
> **Do you have version 1.1.0?** Update to the newest version, and the agent comes back by itself.

### Update to a newer version

Download and unpack the new version as in part 1, and run `sudo ./fps setup` in its directory. It keeps your tests and reports, and it goes back to the old version when the new one does not start.

## Open the web page from another computer

The web page answers only on the computer where the program runs. This protects it, because the page has no encryption. To open it from another computer, make a tunnel with `ssh`. Type this on the computer **in front of you**, with your user name and the name or address of the other one:

```bash
ssh -L 8443:127.0.0.1:8443 USER@COMPUTER
```

Leave that terminal open, and open <http://127.0.0.1:8443/> in your browser. The command works on Linux, on a Mac, and in the PowerShell of Windows.

## Remove it

**The trial of part 1:** stop it, then delete its data and the download.

```bash
cd ~/Downloads/fixingpoint && ./fps down
cd ~ && rm -rf ~/.local/state/fixingpoint ~/.local/state/fps ~/Downloads/fixingpoint
```

**The permanent install of part 3:** choose one of two ways. This one keeps your tests and reports for a later install:

```bash
sudo /usr/local/bin/fps uninstall
```

This one deletes them too:

```bash
sudo /usr/local/bin/fps uninstall --purge
```

![The answer of fps uninstall --purge](images/install/terminal-uninstall.png)

You chose the first way and want to delete the data later? The command `fps` is gone then, so download and unpack the program again, and run `sudo ./fps uninstall --purge` in its directory.

## When something goes wrong

The program says what is wrong and what to do. These are the usual cases.

| You see | What it means | What to do |
|---|---|---|
| `No such file or directory` after `./fps` | You are in another directory | `cd ~/Downloads/fixingpoint`, then try again |
| `Permission denied` after `./fps` | The file lost the right to be started, for example on a USB stick or a shared drive | Unpack the download again in your home directory |
| `Exec format error` | The computer has another kind of processor | Use a computer with an Intel or AMD processor |
| `the Linux kernel ... is too old` | The system is older than kernel 6.3 | Use a newer system, such as Ubuntu 24.04 |
| `fps up does not run as root` | You typed `sudo` in front of `./fps up` | Type it without `sudo` |
| `FixingPointSystem is not running` | It was stopped, or the computer was restarted | `./fps up` |
| `port 8443 is in use by ...` | Another program uses the same port | Stop that program, or use `./fps up --port 9443` and open that port in the browser |
| `this computer has a permanent install` | You did part 3 already | Use `fps` without `./` |
| `local` is offline after the computer was off for more than 30 days | It was off too long to come back by itself | [The two commands of step 4](#step-4-check-it) |
| `fps: command not found` | There is no permanent install yet, or it was removed | Use `./fps` in the directory `fixingpoint`, or do part 3 |
| The browser cannot open the page | The program does not run, or it runs on another computer | `./fps status`, then see [the tunnel](#open-the-web-page-from-another-computer) |
| `The controller rejected this token` | The token is not complete, or it belongs to another install | Copy the whole line of `./fps token` again. After part 3 use `fps token` |

![The sign in page after a wrong token](images/install/web-wrong-token.png)

Nothing fits? Look at the logs, whose place `./fps status` shows, and [open an issue](https://github.com/alrawi/FixingPointSystem/issues/new) with the message and the output of `./fps status`. Never put your token into it.

## What next

- **Test a firewall:** [Test a firewall with two computers](Two-Machines.md) puts the device between two computers. From version 1.2, the second computer needs one file from the first one and one command.
- **All commands:** [CLI](CLI.md), with the details of [the permanent install](CLI.md#the-permanent-install).
- **Other protocols:** [Modules](Modules.md) lists the traffic that comes with the program, and [Module Development](Module-Development.md) shows how to add your own.
