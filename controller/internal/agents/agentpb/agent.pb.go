// SPDX-License-Identifier: GPL-3.0-only
//
// Agent control protocol, contract version 0.2.17.
//
// The controller compiles a test configuration into one Plan per agent. Each
// agent dials the controller, so an agent behind NAT or in a cloud needs no
// inbound port. The controller serves ControllerService over gRPC with mutual
// TLS, and agents are its clients. An agent first calls Register and then
// keeps one bidirectional Session stream open. The controller sends Prepare,
// Start, and Stop commands down the stream, and the agent sends heartbeats,
// command results, and counter snapshots up the stream. The canonical JSON
// form of a Plan is the proto3 JSON mapping of the Plan message, which the
// standalone agent mode reads from a file. See contracts/README.md for the
// state machines, the error codes, and the digest rules.
//
// Version 0.2.0 adds the UpdateRates, StartCapture, and StopCapture commands
// and the signature fields of ModuleRef. It only adds fields and messages, so
// an agent of version 0.1.0 and a controller of version 0.2.0 still register
// and run plans. The controller sends the new commands only to an agent whose
// Capabilities.engine_api is 0.2.0 or later.
//
// Version 0.2.1 adds ModuleRef.settings, the module settings of a plan. It
// only adds a field. An agent of version 0.2.0 ignores the field, so the
// controller sends a plan with module settings only to an agent whose
// Capabilities.engine_api is 0.2.1 or later.
//
// Version 0.2.2 adds the download of a finished capture file: the
// FetchCapture command on the Session stream and the UploadCapture RPC, which
// the agent opens on its own connection when the controller asks. It only adds
// a command, an RPC, and messages. The controller sends FetchCapture only to
// an agent whose Capabilities.engine_api is 0.2.2 or later.
//
// Version 0.2.3 adds StartCaptureCommand.export_tls_keys and Criterion.labels.
// It only adds fields. An agent of an earlier version skips both: it writes
// the TLS key log lines whenever it has them, and it counts every series of the
// metric for a criterion. The controller sends a criterion with labels only to
// an agent whose Capabilities.engine_api is 0.2.3 or later.
//
// Version 0.2.4 adds StopCaptureResult.dropped_overflow, dropped_oversize, and
// cut_at_stop, which split StopCaptureResult.dropped by cause, and corrects
// the text of dropped: it counts sessions, not packets. It only adds optional
// fields. An agent of an earlier version leaves them out, so a reader tells
// "no split" from "zero" by their presence. dropped keeps its field number and
// its meaning as the sum of the three.
//
// Version 0.2.5 adds Capabilities.kernel_release, Capabilities.selected_backend,
// PortInfo.xdp_driver_mode, and the enum XdpMode. It only adds fields. An agent
// of an earlier version leaves them out: kernel_release is empty,
// selected_backend is BACKEND_UNSPECIFIED, and xdp_driver_mode is
// XDP_MODE_UNSPECIFIED, and a reader treats each as "not reported". The
// controller keeps admitting agents by the major and minor part of engine_api.
//
// Version 0.2.6 adds HostPoolSlice.dhcp4 and the message Dhcp4. It only adds a
// field, and an agent of an earlier version does not read it. The controller
// keeps admitting agents by the major and minor part of engine_api.
//
// Version 0.2.7 adds Heartbeat.run_backend, Heartbeat.run_ports, and the
// message RunPort. It only adds fields and a message. An agent of an earlier
// version leaves them out: run_backend is BACKEND_UNSPECIFIED and run_ports is
// empty, and a reader treats both as "not reported". The controller keeps
// admitting agents by the major and minor part of engine_api.
//
// Version 0.2.8 adds Plan.agent_index, the place of the agent among the agents
// of its run. It only adds a field. The agent derives the seed of its
// generators from Plan.seed and the index, so the agents of a run draw
// different streams, and index 0 leaves the seed as it is. An agent of an
// earlier version skips the field and draws the streams of index 0. The
// controller sends the field to every agent and keeps admitting agents by the
// major and minor part of engine_api.
//
// Version 0.2.9 adds no field. It gives HostPoolSlice.count 0 a meaning on a
// server slice: the hosts of the pool run on other agents. An agent below
// 0.2.9 never receives such a slice, because the controller compiles a test
// into one only for agents whose Capabilities.engine_api is 0.2.9 or later.
//
// Version 0.2.10 adds no field. It gives HostPoolSlice.count 0 a meaning on a
// client slice: the hosts of the pool run on other agents and dial servers of
// this plan. A test with clients and servers on different agents compiles only
// for agents whose Capabilities.engine_api is 0.2.10 or later.
//
// Version 0.2.11 adds Plan.drain_timeout, the time that open client sessions
// may take to finish after the load phases. It only adds a field. A plan
// without it keeps the 30 s of earlier versions. An agent below 0.2.11 would
// ignore the field, so the controller compiles a test that sets another time
// only for agents whose Capabilities.engine_api is 0.2.11 or later.
//
// Version 0.2.12 adds StopCaptureResult.sessions_truncated, bytes_truncated,
// and session_limit_bytes, which say what a capture file lacks of the sessions
// that it holds. It only adds optional fields. An agent of an earlier version
// leaves them out, so a reader must not read their absence as 0.
//
// Version 0.2.13 adds CaptureEndCause and StopCaptureResult.ended_by,
// dropped_memory, and dropped_evicted. It only adds an enum and optional
// fields. From this version dropped is the sum of every cause, bytes and
// max_bytes count the sessions that the port filter keeps only, and a capture
// holds at most the smaller of 256 MiB and an eighth of the available memory.
//
// Version 0.2.14 adds StartCaptureCommand.max_session_bytes, how much of each
// session a capture records. It only adds a field. An agent of an earlier
// version skips it and records 1 MiB. From 0.2.12 on it says so in
// StopCaptureResult.session_limit_bytes, and the controller sends no other
// value than 0 and 1048576 to an agent below 0.2.12.
//
// Version 0.2.15 changes no message. An agent from this version on runs the
// scenario contract v0.7 (CON-43). The controller refuses a test whose scenario
// uses pick(), session.server_ip, assert (CON-44), or a template as server_name when an agent of
// the test is older, because that agent would send the template as SNI.
//
// Version 0.2.16 adds Heartbeat.failure_samples and the message FailureSample.
// It only adds a field and a message. An agent of an earlier version sends no
// sample, and a reader shows none.
//
// Version 0.2.17 adds PrepareCommand.module_trees, the message ModuleTree, and
// Capabilities.takes_modules. It only adds fields and a message. The controller
// sends the trees only to an agent that set takes_modules. An agent of an
// earlier version needs every module in its own directory.

// Code generated by protoc-gen-go. DO NOT EDIT.
// versions:
// 	protoc-gen-go v1.36.11
// 	protoc        (unknown)
// source: fps/agent/v1/agent.proto

package agentpb

import (
	protoreflect "google.golang.org/protobuf/reflect/protoreflect"
	protoimpl "google.golang.org/protobuf/runtime/protoimpl"
	durationpb "google.golang.org/protobuf/types/known/durationpb"
	structpb "google.golang.org/protobuf/types/known/structpb"
	timestamppb "google.golang.org/protobuf/types/known/timestamppb"
	reflect "reflect"
	sync "sync"
	unsafe "unsafe"
)

const (
	// Verify that this generated code is sufficiently up-to-date.
	_ = protoimpl.EnforceVersion(20 - protoimpl.MinVersion)
	// Verify that runtime/protoimpl is sufficiently up-to-date.
	_ = protoimpl.EnforceVersion(protoimpl.MaxVersion - 20)
)

// AgentState is the position of the agent in its state machine.
type AgentState int32

const (
	// AGENT_STATE_UNSPECIFIED is never sent.
	AgentState_AGENT_STATE_UNSPECIFIED AgentState = 0
	// AGENT_STATE_IDLE means that the agent holds no plan.
	AgentState_AGENT_STATE_IDLE AgentState = 1
	// AGENT_STATE_PREPARING means that a Prepare call is in progress.
	AgentState_AGENT_STATE_PREPARING AgentState = 2
	// AGENT_STATE_PREPARED means that a plan is loaded and waits for Start.
	AgentState_AGENT_STATE_PREPARED AgentState = 3
	// AGENT_STATE_RUNNING means that the load phases are in progress.
	AgentState_AGENT_STATE_RUNNING AgentState = 4
	// AGENT_STATE_STOPPING means that a ramp down is in progress.
	AgentState_AGENT_STATE_STOPPING AgentState = 5
	// AGENT_STATE_STOPPED means that the run ended and final counters are available.
	AgentState_AGENT_STATE_STOPPED AgentState = 6
	// AGENT_STATE_FAILED means that the run ended because of an agent error.
	AgentState_AGENT_STATE_FAILED AgentState = 7
)

// Enum value maps for AgentState.
var (
	AgentState_name = map[int32]string{
		0: "AGENT_STATE_UNSPECIFIED",
		1: "AGENT_STATE_IDLE",
		2: "AGENT_STATE_PREPARING",
		3: "AGENT_STATE_PREPARED",
		4: "AGENT_STATE_RUNNING",
		5: "AGENT_STATE_STOPPING",
		6: "AGENT_STATE_STOPPED",
		7: "AGENT_STATE_FAILED",
	}
	AgentState_value = map[string]int32{
		"AGENT_STATE_UNSPECIFIED": 0,
		"AGENT_STATE_IDLE":        1,
		"AGENT_STATE_PREPARING":   2,
		"AGENT_STATE_PREPARED":    3,
		"AGENT_STATE_RUNNING":     4,
		"AGENT_STATE_STOPPING":    5,
		"AGENT_STATE_STOPPED":     6,
		"AGENT_STATE_FAILED":      7,
	}
)

func (x AgentState) Enum() *AgentState {
	p := new(AgentState)
	*p = x
	return p
}

func (x AgentState) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (AgentState) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[0].Descriptor()
}

func (AgentState) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[0]
}

func (x AgentState) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use AgentState.Descriptor instead.
func (AgentState) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{0}
}

// Backend names a transport backend.
type Backend int32

const (
	// BACKEND_UNSPECIFIED is never sent.
	Backend_BACKEND_UNSPECIFIED Backend = 0
	// BACKEND_KERNEL uses kernel sockets.
	Backend_BACKEND_KERNEL Backend = 1
	// BACKEND_AF_XDP uses AF_XDP sockets.
	Backend_BACKEND_AF_XDP Backend = 2
	// BACKEND_DPDK uses DPDK poll mode drivers.
	Backend_BACKEND_DPDK Backend = 3
)

// Enum value maps for Backend.
var (
	Backend_name = map[int32]string{
		0: "BACKEND_UNSPECIFIED",
		1: "BACKEND_KERNEL",
		2: "BACKEND_AF_XDP",
		3: "BACKEND_DPDK",
	}
	Backend_value = map[string]int32{
		"BACKEND_UNSPECIFIED": 0,
		"BACKEND_KERNEL":      1,
		"BACKEND_AF_XDP":      2,
		"BACKEND_DPDK":        3,
	}
)

func (x Backend) Enum() *Backend {
	p := new(Backend)
	*p = x
	return p
}

func (x Backend) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (Backend) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[1].Descriptor()
}

func (Backend) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[1]
}

func (x Backend) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use Backend.Descriptor instead.
func (Backend) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{1}
}

// XdpMode is the XDP attach and bind mode of a port, as the agent measured it.
// It is a hint for a driver table in an operator view and in a report: it says
// how much of the rate that a driver can reach the agent may expect, and it
// changes no command, no plan, and no verdict. A reader must not select a
// backend or refuse a run from it.
type XdpMode int32

const (
	// XDP_MODE_UNSPECIFIED means that the agent did not report a mode. It is the
	// value for a port that no AF_XDP queue uses, for a backend other than
	// BACKEND_AF_XDP, and for an agent of 0.2.4 or earlier.
	XdpMode_XDP_MODE_UNSPECIFIED XdpMode = 0
	// XDP_MODE_GENERIC is the program in the generic (skb) hook after the kernel
	// allocated a buffer. Every device supports it, and it is the slowest mode.
	XdpMode_XDP_MODE_GENERIC XdpMode = 1
	// XDP_MODE_NATIVE is the program in the driver with copy mode sockets: the
	// kernel copies each frame between its own buffers and the UMEM.
	XdpMode_XDP_MODE_NATIVE XdpMode = 2
	// XDP_MODE_ZERO_COPY is the program in the driver with zero copy sockets: the
	// driver writes and reads frames in the UMEM directly.
	XdpMode_XDP_MODE_ZERO_COPY XdpMode = 3
)

// Enum value maps for XdpMode.
var (
	XdpMode_name = map[int32]string{
		0: "XDP_MODE_UNSPECIFIED",
		1: "XDP_MODE_GENERIC",
		2: "XDP_MODE_NATIVE",
		3: "XDP_MODE_ZERO_COPY",
	}
	XdpMode_value = map[string]int32{
		"XDP_MODE_UNSPECIFIED": 0,
		"XDP_MODE_GENERIC":     1,
		"XDP_MODE_NATIVE":      2,
		"XDP_MODE_ZERO_COPY":   3,
	}
)

func (x XdpMode) Enum() *XdpMode {
	p := new(XdpMode)
	*p = x
	return p
}

func (x XdpMode) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (XdpMode) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[2].Descriptor()
}

func (XdpMode) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[2]
}

func (x XdpMode) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use XdpMode.Descriptor instead.
func (XdpMode) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{2}
}

// Topology matches the topology field of the test configuration.
type Topology int32

const (
	// TOPOLOGY_UNSPECIFIED is invalid in a plan.
	Topology_TOPOLOGY_UNSPECIFIED Topology = 0
	// TOPOLOGY_APP_SIM emulates clients and servers.
	Topology_TOPOLOGY_APP_SIM Topology = 1
	// TOPOLOGY_CLIENT_SIM emulates clients against real servers.
	Topology_TOPOLOGY_CLIENT_SIM Topology = 2
	// TOPOLOGY_SERVER_SIM emulates servers for real clients.
	Topology_TOPOLOGY_SERVER_SIM Topology = 3
)

// Enum value maps for Topology.
var (
	Topology_name = map[int32]string{
		0: "TOPOLOGY_UNSPECIFIED",
		1: "TOPOLOGY_APP_SIM",
		2: "TOPOLOGY_CLIENT_SIM",
		3: "TOPOLOGY_SERVER_SIM",
	}
	Topology_value = map[string]int32{
		"TOPOLOGY_UNSPECIFIED": 0,
		"TOPOLOGY_APP_SIM":     1,
		"TOPOLOGY_CLIENT_SIM":  2,
		"TOPOLOGY_SERVER_SIM":  3,
	}
)

func (x Topology) Enum() *Topology {
	p := new(Topology)
	*p = x
	return p
}

func (x Topology) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (Topology) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[3].Descriptor()
}

func (Topology) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[3]
}

func (x Topology) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use Topology.Descriptor instead.
func (Topology) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{3}
}

// HostRole matches the role field of a host pool.
type HostRole int32

const (
	// HOST_ROLE_UNSPECIFIED is invalid in a plan.
	HostRole_HOST_ROLE_UNSPECIFIED HostRole = 0
	// HOST_ROLE_CLIENT hosts open sessions.
	HostRole_HOST_ROLE_CLIENT HostRole = 1
	// HOST_ROLE_SERVER hosts accept sessions.
	HostRole_HOST_ROLE_SERVER HostRole = 2
)

// Enum value maps for HostRole.
var (
	HostRole_name = map[int32]string{
		0: "HOST_ROLE_UNSPECIFIED",
		1: "HOST_ROLE_CLIENT",
		2: "HOST_ROLE_SERVER",
	}
	HostRole_value = map[string]int32{
		"HOST_ROLE_UNSPECIFIED": 0,
		"HOST_ROLE_CLIENT":      1,
		"HOST_ROLE_SERVER":      2,
	}
)

func (x HostRole) Enum() *HostRole {
	p := new(HostRole)
	*p = x
	return p
}

func (x HostRole) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (HostRole) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[4].Descriptor()
}

func (HostRole) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[4]
}

func (x HostRole) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use HostRole.Descriptor instead.
func (HostRole) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{4}
}

// PhaseShape matches the shape field of a load phase.
type PhaseShape int32

const (
	// PHASE_SHAPE_UNSPECIFIED is invalid in a plan.
	PhaseShape_PHASE_SHAPE_UNSPECIFIED PhaseShape = 0
	// PHASE_SHAPE_HOLD keeps start_fraction for the whole phase.
	PhaseShape_PHASE_SHAPE_HOLD PhaseShape = 1
	// PHASE_SHAPE_LINEAR moves from start_fraction to end_fraction linearly.
	PhaseShape_PHASE_SHAPE_LINEAR PhaseShape = 2
	// PHASE_SHAPE_STEP moves from start_fraction to end_fraction in equal steps.
	PhaseShape_PHASE_SHAPE_STEP PhaseShape = 3
)

// Enum value maps for PhaseShape.
var (
	PhaseShape_name = map[int32]string{
		0: "PHASE_SHAPE_UNSPECIFIED",
		1: "PHASE_SHAPE_HOLD",
		2: "PHASE_SHAPE_LINEAR",
		3: "PHASE_SHAPE_STEP",
	}
	PhaseShape_value = map[string]int32{
		"PHASE_SHAPE_UNSPECIFIED": 0,
		"PHASE_SHAPE_HOLD":        1,
		"PHASE_SHAPE_LINEAR":      2,
		"PHASE_SHAPE_STEP":        3,
	}
)

func (x PhaseShape) Enum() *PhaseShape {
	p := new(PhaseShape)
	*p = x
	return p
}

func (x PhaseShape) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (PhaseShape) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[5].Descriptor()
}

func (PhaseShape) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[5]
}

func (x PhaseShape) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use PhaseShape.Descriptor instead.
func (PhaseShape) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{5}
}

// StopMode selects how Stop ends a run.
type StopMode int32

const (
	// STOP_MODE_UNSPECIFIED is treated as STOP_MODE_RAMP_DOWN.
	StopMode_STOP_MODE_UNSPECIFIED StopMode = 0
	// STOP_MODE_RAMP_DOWN stops new sessions and lets open sessions finish
	// within the drain timeout.
	StopMode_STOP_MODE_RAMP_DOWN StopMode = 1
	// STOP_MODE_ABORT resets every open session at once.
	StopMode_STOP_MODE_ABORT StopMode = 2
)

// Enum value maps for StopMode.
var (
	StopMode_name = map[int32]string{
		0: "STOP_MODE_UNSPECIFIED",
		1: "STOP_MODE_RAMP_DOWN",
		2: "STOP_MODE_ABORT",
	}
	StopMode_value = map[string]int32{
		"STOP_MODE_UNSPECIFIED": 0,
		"STOP_MODE_RAMP_DOWN":   1,
		"STOP_MODE_ABORT":       2,
	}
)

func (x StopMode) Enum() *StopMode {
	p := new(StopMode)
	*p = x
	return p
}

func (x StopMode) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (StopMode) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[6].Descriptor()
}

func (StopMode) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[6]
}

func (x StopMode) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use StopMode.Descriptor instead.
func (StopMode) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{6}
}

// CriterionOp matches the op field of a criterion.
type CriterionOp int32

const (
	// CRITERION_OP_UNSPECIFIED is invalid in a plan.
	CriterionOp_CRITERION_OP_UNSPECIFIED CriterionOp = 0
	// CRITERION_OP_LT is the < operator.
	CriterionOp_CRITERION_OP_LT CriterionOp = 1
	// CRITERION_OP_LE is the <= operator.
	CriterionOp_CRITERION_OP_LE CriterionOp = 2
	// CRITERION_OP_GT is the > operator.
	CriterionOp_CRITERION_OP_GT CriterionOp = 3
	// CRITERION_OP_GE is the >= operator.
	CriterionOp_CRITERION_OP_GE CriterionOp = 4
	// CRITERION_OP_EQ is the == operator.
	CriterionOp_CRITERION_OP_EQ CriterionOp = 5
	// CRITERION_OP_NE is the != operator.
	CriterionOp_CRITERION_OP_NE CriterionOp = 6
)

// Enum value maps for CriterionOp.
var (
	CriterionOp_name = map[int32]string{
		0: "CRITERION_OP_UNSPECIFIED",
		1: "CRITERION_OP_LT",
		2: "CRITERION_OP_LE",
		3: "CRITERION_OP_GT",
		4: "CRITERION_OP_GE",
		5: "CRITERION_OP_EQ",
		6: "CRITERION_OP_NE",
	}
	CriterionOp_value = map[string]int32{
		"CRITERION_OP_UNSPECIFIED": 0,
		"CRITERION_OP_LT":          1,
		"CRITERION_OP_LE":          2,
		"CRITERION_OP_GT":          3,
		"CRITERION_OP_GE":          4,
		"CRITERION_OP_EQ":          5,
		"CRITERION_OP_NE":          6,
	}
)

func (x CriterionOp) Enum() *CriterionOp {
	p := new(CriterionOp)
	*p = x
	return p
}

func (x CriterionOp) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (CriterionOp) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[7].Descriptor()
}

func (CriterionOp) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[7]
}

func (x CriterionOp) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use CriterionOp.Descriptor instead.
func (CriterionOp) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{7}
}

// ErrorCode classifies a failed command. The numbers equal the gRPC status
// codes of the same name, so implementations can map them directly.
type ErrorCode int32

const (
	// ERROR_CODE_UNSPECIFIED is never sent.
	ErrorCode_ERROR_CODE_UNSPECIFIED ErrorCode = 0
	// ERROR_CODE_INVALID_ARGUMENT means that the command breaks a rule of this contract.
	ErrorCode_ERROR_CODE_INVALID_ARGUMENT ErrorCode = 3
	// ERROR_CODE_NOT_FOUND means that the plan_id does not name the loaded plan.
	ErrorCode_ERROR_CODE_NOT_FOUND ErrorCode = 5
	// ERROR_CODE_RESOURCE_EXHAUSTED means that the plan needs more workers,
	// cores, or ports than the agent has.
	ErrorCode_ERROR_CODE_RESOURCE_EXHAUSTED ErrorCode = 8
	// ERROR_CODE_FAILED_PRECONDITION means that the command is out of order for
	// the agent state, or that a module digest does not match.
	ErrorCode_ERROR_CODE_FAILED_PRECONDITION ErrorCode = 9
	// ERROR_CODE_UNIMPLEMENTED means that the plan needs a backend or module
	// type that the agent does not support.
	ErrorCode_ERROR_CODE_UNIMPLEMENTED ErrorCode = 12
	// ERROR_CODE_INTERNAL means that the agent failed for a reason of its own.
	ErrorCode_ERROR_CODE_INTERNAL ErrorCode = 13
)

// Enum value maps for ErrorCode.
var (
	ErrorCode_name = map[int32]string{
		0:  "ERROR_CODE_UNSPECIFIED",
		3:  "ERROR_CODE_INVALID_ARGUMENT",
		5:  "ERROR_CODE_NOT_FOUND",
		8:  "ERROR_CODE_RESOURCE_EXHAUSTED",
		9:  "ERROR_CODE_FAILED_PRECONDITION",
		12: "ERROR_CODE_UNIMPLEMENTED",
		13: "ERROR_CODE_INTERNAL",
	}
	ErrorCode_value = map[string]int32{
		"ERROR_CODE_UNSPECIFIED":         0,
		"ERROR_CODE_INVALID_ARGUMENT":    3,
		"ERROR_CODE_NOT_FOUND":           5,
		"ERROR_CODE_RESOURCE_EXHAUSTED":  8,
		"ERROR_CODE_FAILED_PRECONDITION": 9,
		"ERROR_CODE_UNIMPLEMENTED":       12,
		"ERROR_CODE_INTERNAL":            13,
	}
)

func (x ErrorCode) Enum() *ErrorCode {
	p := new(ErrorCode)
	*p = x
	return p
}

func (x ErrorCode) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (ErrorCode) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[8].Descriptor()
}

func (ErrorCode) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[8]
}

func (x ErrorCode) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use ErrorCode.Descriptor instead.
func (ErrorCode) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{8}
}

// CaptureEndCause says what ended a capture.
type CaptureEndCause int32

const (
	// CAPTURE_END_CAUSE_UNSPECIFIED is never sent.
	CaptureEndCause_CAPTURE_END_CAUSE_UNSPECIFIED CaptureEndCause = 0
	// CAPTURE_END_CAUSE_STOP means that a StopCapture command ended it.
	CaptureEndCause_CAPTURE_END_CAUSE_STOP CaptureEndCause = 1
	// CAPTURE_END_CAUSE_MAX_BYTES means that it reached max_bytes.
	CaptureEndCause_CAPTURE_END_CAUSE_MAX_BYTES CaptureEndCause = 2
	// CAPTURE_END_CAUSE_MAX_DURATION means that it reached max_duration.
	CaptureEndCause_CAPTURE_END_CAUSE_MAX_DURATION CaptureEndCause = 3
	// CAPTURE_END_CAUSE_RUN_END means that it ran until the run ended.
	CaptureEndCause_CAPTURE_END_CAUSE_RUN_END CaptureEndCause = 4
)

// Enum value maps for CaptureEndCause.
var (
	CaptureEndCause_name = map[int32]string{
		0: "CAPTURE_END_CAUSE_UNSPECIFIED",
		1: "CAPTURE_END_CAUSE_STOP",
		2: "CAPTURE_END_CAUSE_MAX_BYTES",
		3: "CAPTURE_END_CAUSE_MAX_DURATION",
		4: "CAPTURE_END_CAUSE_RUN_END",
	}
	CaptureEndCause_value = map[string]int32{
		"CAPTURE_END_CAUSE_UNSPECIFIED":  0,
		"CAPTURE_END_CAUSE_STOP":         1,
		"CAPTURE_END_CAUSE_MAX_BYTES":    2,
		"CAPTURE_END_CAUSE_MAX_DURATION": 3,
		"CAPTURE_END_CAUSE_RUN_END":      4,
	}
)

func (x CaptureEndCause) Enum() *CaptureEndCause {
	p := new(CaptureEndCause)
	*p = x
	return p
}

func (x CaptureEndCause) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (CaptureEndCause) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[9].Descriptor()
}

func (CaptureEndCause) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[9]
}

func (x CaptureEndCause) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use CaptureEndCause.Descriptor instead.
func (CaptureEndCause) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{9}
}

// LoadObjective matches the objective type of the test configuration.
type LoadObjective int32

const (
	// LOAD_OBJECTIVE_UNSPECIFIED is invalid in a plan.
	LoadObjective_LOAD_OBJECTIVE_UNSPECIFIED LoadObjective = 0
	// LOAD_OBJECTIVE_CONCURRENT_SESSIONS targets open sessions.
	LoadObjective_LOAD_OBJECTIVE_CONCURRENT_SESSIONS LoadObjective = 1
	// LOAD_OBJECTIVE_SESSIONS_PER_SECOND targets the session open rate.
	LoadObjective_LOAD_OBJECTIVE_SESSIONS_PER_SECOND LoadObjective = 2
	// LOAD_OBJECTIVE_THROUGHPUT_BPS targets bits per second.
	LoadObjective_LOAD_OBJECTIVE_THROUGHPUT_BPS LoadObjective = 3
	// LOAD_OBJECTIVE_SIMULATED_USERS targets active simulated users.
	LoadObjective_LOAD_OBJECTIVE_SIMULATED_USERS LoadObjective = 4
)

// Enum value maps for LoadObjective.
var (
	LoadObjective_name = map[int32]string{
		0: "LOAD_OBJECTIVE_UNSPECIFIED",
		1: "LOAD_OBJECTIVE_CONCURRENT_SESSIONS",
		2: "LOAD_OBJECTIVE_SESSIONS_PER_SECOND",
		3: "LOAD_OBJECTIVE_THROUGHPUT_BPS",
		4: "LOAD_OBJECTIVE_SIMULATED_USERS",
	}
	LoadObjective_value = map[string]int32{
		"LOAD_OBJECTIVE_UNSPECIFIED":         0,
		"LOAD_OBJECTIVE_CONCURRENT_SESSIONS": 1,
		"LOAD_OBJECTIVE_SESSIONS_PER_SECOND": 2,
		"LOAD_OBJECTIVE_THROUGHPUT_BPS":      3,
		"LOAD_OBJECTIVE_SIMULATED_USERS":     4,
	}
)

func (x LoadObjective) Enum() *LoadObjective {
	p := new(LoadObjective)
	*p = x
	return p
}

func (x LoadObjective) String() string {
	return protoimpl.X.EnumStringOf(x.Descriptor(), protoreflect.EnumNumber(x))
}

func (LoadObjective) Descriptor() protoreflect.EnumDescriptor {
	return file_fps_agent_v1_agent_proto_enumTypes[10].Descriptor()
}

func (LoadObjective) Type() protoreflect.EnumType {
	return &file_fps_agent_v1_agent_proto_enumTypes[10]
}

func (x LoadObjective) Number() protoreflect.EnumNumber {
	return protoreflect.EnumNumber(x)
}

// Deprecated: Use LoadObjective.Descriptor instead.
func (LoadObjective) EnumDescriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{10}
}

// RegisterRequest announces an agent to the controller.
type RegisterRequest struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// agent_id is the stable identity of the agent. It must equal the identity
	// in the client certificate of the connection.
	AgentId string `protobuf:"bytes,1,opt,name=agent_id,json=agentId,proto3" json:"agent_id,omitempty"`
	// capabilities describes what the agent can run.
	Capabilities *Capabilities `protobuf:"bytes,2,opt,name=capabilities,proto3" json:"capabilities,omitempty"`
	// state is the agent state at the time of the call. An agent that dials
	// for the first time reports AGENT_STATE_IDLE.
	State AgentState `protobuf:"varint,3,opt,name=state,proto3,enum=fps.agent.v1.AgentState" json:"state,omitempty"`
	// plan_id names the loaded plan, or is empty in AGENT_STATE_IDLE. It lets
	// the controller resume a run after a lost connection.
	PlanId        string `protobuf:"bytes,4,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *RegisterRequest) Reset() {
	*x = RegisterRequest{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[0]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *RegisterRequest) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*RegisterRequest) ProtoMessage() {}

func (x *RegisterRequest) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[0]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use RegisterRequest.ProtoReflect.Descriptor instead.
func (*RegisterRequest) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{0}
}

func (x *RegisterRequest) GetAgentId() string {
	if x != nil {
		return x.AgentId
	}
	return ""
}

func (x *RegisterRequest) GetCapabilities() *Capabilities {
	if x != nil {
		return x.Capabilities
	}
	return nil
}

func (x *RegisterRequest) GetState() AgentState {
	if x != nil {
		return x.State
	}
	return AgentState_AGENT_STATE_UNSPECIFIED
}

func (x *RegisterRequest) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

// RegisterResponse returns the session parameters.
type RegisterResponse struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// controller_id names the controller instance.
	ControllerId string `protobuf:"bytes,1,opt,name=controller_id,json=controllerId,proto3" json:"controller_id,omitempty"`
	// agent_id echoes the identity of the agent.
	AgentId string `protobuf:"bytes,2,opt,name=agent_id,json=agentId,proto3" json:"agent_id,omitempty"`
	// session_token authorizes one Session stream. Each Register call returns
	// a new token and revokes the previous one.
	SessionToken string `protobuf:"bytes,3,opt,name=session_token,json=sessionToken,proto3" json:"session_token,omitempty"`
	// heartbeat_interval is the period at which the agent sends a heartbeat.
	HeartbeatInterval *durationpb.Duration `protobuf:"bytes,4,opt,name=heartbeat_interval,json=heartbeatInterval,proto3" json:"heartbeat_interval,omitempty"`
	// heartbeat_timeout is the silence after which either side treats the
	// session as lost. It must exceed heartbeat_interval. The agent aborts any
	// run when the controller sends nothing for this long.
	HeartbeatTimeout *durationpb.Duration `protobuf:"bytes,5,opt,name=heartbeat_timeout,json=heartbeatTimeout,proto3" json:"heartbeat_timeout,omitempty"`
	unknownFields    protoimpl.UnknownFields
	sizeCache        protoimpl.SizeCache
}

func (x *RegisterResponse) Reset() {
	*x = RegisterResponse{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[1]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *RegisterResponse) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*RegisterResponse) ProtoMessage() {}

func (x *RegisterResponse) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[1]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use RegisterResponse.ProtoReflect.Descriptor instead.
func (*RegisterResponse) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{1}
}

func (x *RegisterResponse) GetControllerId() string {
	if x != nil {
		return x.ControllerId
	}
	return ""
}

func (x *RegisterResponse) GetAgentId() string {
	if x != nil {
		return x.AgentId
	}
	return ""
}

func (x *RegisterResponse) GetSessionToken() string {
	if x != nil {
		return x.SessionToken
	}
	return ""
}

func (x *RegisterResponse) GetHeartbeatInterval() *durationpb.Duration {
	if x != nil {
		return x.HeartbeatInterval
	}
	return nil
}

func (x *RegisterResponse) GetHeartbeatTimeout() *durationpb.Duration {
	if x != nil {
		return x.HeartbeatTimeout
	}
	return nil
}

// Capabilities describes one agent. Field names follow the Agent and
// Capabilities schemas of the controller OpenAPI document.
type Capabilities struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// agent_version is the agent build version.
	AgentVersion string `protobuf:"bytes,1,opt,name=agent_version,json=agentVersion,proto3" json:"agent_version,omitempty"`
	// engine_api is the contract version that the agent implements, such as 0.1.0.
	EngineApi string `protobuf:"bytes,2,opt,name=engine_api,json=engineApi,proto3" json:"engine_api,omitempty"`
	// backends lists the transport backends that the agent supports.
	Backends []Backend `protobuf:"varint,3,rep,packed,name=backends,proto3,enum=fps.agent.v1.Backend" json:"backends,omitempty"`
	// cores is the number of workers that the agent can run.
	Cores uint32 `protobuf:"varint,4,opt,name=cores,proto3" json:"cores,omitempty"`
	// memory_bytes is the memory available for sessions.
	MemoryBytes uint64 `protobuf:"varint,5,opt,name=memory_bytes,json=memoryBytes,proto3" json:"memory_bytes,omitempty"`
	// ports lists the traffic interfaces.
	Ports []*PortInfo `protobuf:"bytes,6,rep,name=ports,proto3" json:"ports,omitempty"`
	// modules lists the installed modules with their digests.
	Modules []*ModuleRef `protobuf:"bytes,7,rep,name=modules,proto3" json:"modules,omitempty"`
	// labels are operator assigned key and value pairs.
	Labels map[string]string `protobuf:"bytes,8,rep,name=labels,proto3" json:"labels,omitempty" protobuf_key:"bytes,1,opt,name=key" protobuf_val:"bytes,2,opt,name=value"`
	// kernel_release is the kernel release string of the host, as uname -r
	// prints it, such as 6.8.0-45-generic. It is empty for an agent of 0.2.4 or
	// earlier and when the agent cannot read it. Added in 0.2.5.
	KernelRelease string `protobuf:"bytes,9,opt,name=kernel_release,json=kernelRelease,proto3" json:"kernel_release,omitempty"`
	// selected_backend is the backend that the agent selected and started, one
	// entry of backends. It is BACKEND_UNSPECIFIED for an agent of 0.2.4 or
	// earlier, which always used BACKEND_KERNEL. Added in 0.2.5.
	SelectedBackend Backend `protobuf:"varint,10,opt,name=selected_backend,json=selectedBackend,proto3,enum=fps.agent.v1.Backend" json:"selected_backend,omitempty"`
	// takes_modules says that the agent runs a module that is not in its
	// directory from PrepareCommand.module_trees, unless the module has an
	// extension.wasm or native functions. It is false when the operator of the
	// agent allows installed modules only. Added in 0.2.17.
	TakesModules  bool `protobuf:"varint,11,opt,name=takes_modules,json=takesModules,proto3" json:"takes_modules,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *Capabilities) Reset() {
	*x = Capabilities{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[2]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *Capabilities) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*Capabilities) ProtoMessage() {}

func (x *Capabilities) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[2]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use Capabilities.ProtoReflect.Descriptor instead.
func (*Capabilities) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{2}
}

func (x *Capabilities) GetAgentVersion() string {
	if x != nil {
		return x.AgentVersion
	}
	return ""
}

func (x *Capabilities) GetEngineApi() string {
	if x != nil {
		return x.EngineApi
	}
	return ""
}

func (x *Capabilities) GetBackends() []Backend {
	if x != nil {
		return x.Backends
	}
	return nil
}

func (x *Capabilities) GetCores() uint32 {
	if x != nil {
		return x.Cores
	}
	return 0
}

func (x *Capabilities) GetMemoryBytes() uint64 {
	if x != nil {
		return x.MemoryBytes
	}
	return 0
}

func (x *Capabilities) GetPorts() []*PortInfo {
	if x != nil {
		return x.Ports
	}
	return nil
}

func (x *Capabilities) GetModules() []*ModuleRef {
	if x != nil {
		return x.Modules
	}
	return nil
}

func (x *Capabilities) GetLabels() map[string]string {
	if x != nil {
		return x.Labels
	}
	return nil
}

func (x *Capabilities) GetKernelRelease() string {
	if x != nil {
		return x.KernelRelease
	}
	return ""
}

func (x *Capabilities) GetSelectedBackend() Backend {
	if x != nil {
		return x.SelectedBackend
	}
	return Backend_BACKEND_UNSPECIFIED
}

func (x *Capabilities) GetTakesModules() bool {
	if x != nil {
		return x.TakesModules
	}
	return false
}

// PortInfo describes one traffic interface of the agent.
type PortInfo struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the interface name, such as eth1.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// driver is the kernel or poll mode driver name.
	Driver string `protobuf:"bytes,2,opt,name=driver,proto3" json:"driver,omitempty"`
	// speed_mbps is the link speed.
	SpeedMbps uint32 `protobuf:"varint,3,opt,name=speed_mbps,json=speedMbps,proto3" json:"speed_mbps,omitempty"`
	// mac is the hardware address in lowercase colon notation.
	Mac string `protobuf:"bytes,4,opt,name=mac,proto3" json:"mac,omitempty"`
	// mtu is the configured MTU.
	Mtu uint32 `protobuf:"varint,5,opt,name=mtu,proto3" json:"mtu,omitempty"`
	// xdp_driver_mode is the XDP mode of the port, a driver table hint (see
	// XdpMode). It is XDP_MODE_UNSPECIFIED unless the selected backend is
	// BACKEND_AF_XDP and the agent bound a queue of this port. Added in 0.2.5.
	// The mode that a run really bound is in Heartbeat.run_ports.
	XdpDriverMode XdpMode `protobuf:"varint,6,opt,name=xdp_driver_mode,json=xdpDriverMode,proto3,enum=fps.agent.v1.XdpMode" json:"xdp_driver_mode,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *PortInfo) Reset() {
	*x = PortInfo{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[3]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *PortInfo) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*PortInfo) ProtoMessage() {}

func (x *PortInfo) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[3]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use PortInfo.ProtoReflect.Descriptor instead.
func (*PortInfo) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{3}
}

func (x *PortInfo) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *PortInfo) GetDriver() string {
	if x != nil {
		return x.Driver
	}
	return ""
}

func (x *PortInfo) GetSpeedMbps() uint32 {
	if x != nil {
		return x.SpeedMbps
	}
	return 0
}

func (x *PortInfo) GetMac() string {
	if x != nil {
		return x.Mac
	}
	return ""
}

func (x *PortInfo) GetMtu() uint32 {
	if x != nil {
		return x.Mtu
	}
	return 0
}

func (x *PortInfo) GetXdpDriverMode() XdpMode {
	if x != nil {
		return x.XdpDriverMode
	}
	return XdpMode_XDP_MODE_UNSPECIFIED
}

// SessionRequest is one message from the agent to the controller on the
// Session stream.
type SessionRequest struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// body holds exactly one message.
	//
	// Types that are valid to be assigned to Body:
	//
	//	*SessionRequest_Open
	//	*SessionRequest_Heartbeat
	//	*SessionRequest_Result
	//	*SessionRequest_Snapshot
	Body          isSessionRequest_Body `protobuf_oneof:"body"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *SessionRequest) Reset() {
	*x = SessionRequest{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[4]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *SessionRequest) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*SessionRequest) ProtoMessage() {}

func (x *SessionRequest) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[4]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use SessionRequest.ProtoReflect.Descriptor instead.
func (*SessionRequest) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{4}
}

func (x *SessionRequest) GetBody() isSessionRequest_Body {
	if x != nil {
		return x.Body
	}
	return nil
}

func (x *SessionRequest) GetOpen() *SessionOpen {
	if x != nil {
		if x, ok := x.Body.(*SessionRequest_Open); ok {
			return x.Open
		}
	}
	return nil
}

func (x *SessionRequest) GetHeartbeat() *Heartbeat {
	if x != nil {
		if x, ok := x.Body.(*SessionRequest_Heartbeat); ok {
			return x.Heartbeat
		}
	}
	return nil
}

func (x *SessionRequest) GetResult() *CommandResult {
	if x != nil {
		if x, ok := x.Body.(*SessionRequest_Result); ok {
			return x.Result
		}
	}
	return nil
}

func (x *SessionRequest) GetSnapshot() *CounterSnapshot {
	if x != nil {
		if x, ok := x.Body.(*SessionRequest_Snapshot); ok {
			return x.Snapshot
		}
	}
	return nil
}

type isSessionRequest_Body interface {
	isSessionRequest_Body()
}

type SessionRequest_Open struct {
	// open must be the first message of the stream and must not repeat.
	Open *SessionOpen `protobuf:"bytes,1,opt,name=open,proto3,oneof"`
}

type SessionRequest_Heartbeat struct {
	// heartbeat renews the session and reports the agent state.
	Heartbeat *Heartbeat `protobuf:"bytes,2,opt,name=heartbeat,proto3,oneof"`
}

type SessionRequest_Result struct {
	// result answers one command.
	Result *CommandResult `protobuf:"bytes,3,opt,name=result,proto3,oneof"`
}

type SessionRequest_Snapshot struct {
	// snapshot carries one counter snapshot of a prepared or running plan.
	Snapshot *CounterSnapshot `protobuf:"bytes,4,opt,name=snapshot,proto3,oneof"`
}

func (*SessionRequest_Open) isSessionRequest_Body() {}

func (*SessionRequest_Heartbeat) isSessionRequest_Body() {}

func (*SessionRequest_Result) isSessionRequest_Body() {}

func (*SessionRequest_Snapshot) isSessionRequest_Body() {}

// SessionResponse is one message from the controller to the agent on the
// Session stream.
type SessionResponse struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// command_id is positive and unique within the session for a command, and
	// zero for a heartbeat acknowledgement. The agent echoes it in
	// CommandResult.command_id.
	CommandId uint64 `protobuf:"varint,1,opt,name=command_id,json=commandId,proto3" json:"command_id,omitempty"`
	// body holds exactly one message.
	//
	// Types that are valid to be assigned to Body:
	//
	//	*SessionResponse_HeartbeatAck
	//	*SessionResponse_Prepare
	//	*SessionResponse_Start
	//	*SessionResponse_Stop
	//	*SessionResponse_UpdateRates
	//	*SessionResponse_StartCapture
	//	*SessionResponse_StopCapture
	//	*SessionResponse_FetchCapture
	Body          isSessionResponse_Body `protobuf_oneof:"body"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *SessionResponse) Reset() {
	*x = SessionResponse{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[5]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *SessionResponse) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*SessionResponse) ProtoMessage() {}

func (x *SessionResponse) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[5]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use SessionResponse.ProtoReflect.Descriptor instead.
func (*SessionResponse) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{5}
}

func (x *SessionResponse) GetCommandId() uint64 {
	if x != nil {
		return x.CommandId
	}
	return 0
}

func (x *SessionResponse) GetBody() isSessionResponse_Body {
	if x != nil {
		return x.Body
	}
	return nil
}

func (x *SessionResponse) GetHeartbeatAck() *HeartbeatAck {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_HeartbeatAck); ok {
			return x.HeartbeatAck
		}
	}
	return nil
}

func (x *SessionResponse) GetPrepare() *PrepareCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_Prepare); ok {
			return x.Prepare
		}
	}
	return nil
}

func (x *SessionResponse) GetStart() *StartCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_Start); ok {
			return x.Start
		}
	}
	return nil
}

func (x *SessionResponse) GetStop() *StopCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_Stop); ok {
			return x.Stop
		}
	}
	return nil
}

func (x *SessionResponse) GetUpdateRates() *UpdateRatesCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_UpdateRates); ok {
			return x.UpdateRates
		}
	}
	return nil
}

func (x *SessionResponse) GetStartCapture() *StartCaptureCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_StartCapture); ok {
			return x.StartCapture
		}
	}
	return nil
}

func (x *SessionResponse) GetStopCapture() *StopCaptureCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_StopCapture); ok {
			return x.StopCapture
		}
	}
	return nil
}

func (x *SessionResponse) GetFetchCapture() *FetchCaptureCommand {
	if x != nil {
		if x, ok := x.Body.(*SessionResponse_FetchCapture); ok {
			return x.FetchCapture
		}
	}
	return nil
}

type isSessionResponse_Body interface {
	isSessionResponse_Body()
}

type SessionResponse_HeartbeatAck struct {
	// heartbeat_ack answers one heartbeat.
	HeartbeatAck *HeartbeatAck `protobuf:"bytes,2,opt,name=heartbeat_ack,json=heartbeatAck,proto3,oneof"`
}

type SessionResponse_Prepare struct {
	// prepare loads a plan.
	Prepare *PrepareCommand `protobuf:"bytes,3,opt,name=prepare,proto3,oneof"`
}

type SessionResponse_Start struct {
	// start begins the load phases of the prepared plan.
	Start *StartCommand `protobuf:"bytes,4,opt,name=start,proto3,oneof"`
}

type SessionResponse_Stop struct {
	// stop ends a run or releases an unstarted plan.
	Stop *StopCommand `protobuf:"bytes,5,opt,name=stop,proto3,oneof"`
}

type SessionResponse_UpdateRates struct {
	// update_rates changes the steady state targets of a running plan.
	UpdateRates *UpdateRatesCommand `protobuf:"bytes,6,opt,name=update_rates,json=updateRates,proto3,oneof"`
}

type SessionResponse_StartCapture struct {
	// start_capture starts a packet capture on a running plan.
	StartCapture *StartCaptureCommand `protobuf:"bytes,7,opt,name=start_capture,json=startCapture,proto3,oneof"`
}

type SessionResponse_StopCapture struct {
	// stop_capture ends one packet capture.
	StopCapture *StopCaptureCommand `protobuf:"bytes,8,opt,name=stop_capture,json=stopCapture,proto3,oneof"`
}

type SessionResponse_FetchCapture struct {
	// fetch_capture asks the agent to upload a finished capture file.
	FetchCapture *FetchCaptureCommand `protobuf:"bytes,9,opt,name=fetch_capture,json=fetchCapture,proto3,oneof"`
}

func (*SessionResponse_HeartbeatAck) isSessionResponse_Body() {}

func (*SessionResponse_Prepare) isSessionResponse_Body() {}

func (*SessionResponse_Start) isSessionResponse_Body() {}

func (*SessionResponse_Stop) isSessionResponse_Body() {}

func (*SessionResponse_UpdateRates) isSessionResponse_Body() {}

func (*SessionResponse_StartCapture) isSessionResponse_Body() {}

func (*SessionResponse_StopCapture) isSessionResponse_Body() {}

func (*SessionResponse_FetchCapture) isSessionResponse_Body() {}

// SessionOpen binds the stream to a registration.
type SessionOpen struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// agent_id is the identity from RegisterRequest.agent_id.
	AgentId string `protobuf:"bytes,1,opt,name=agent_id,json=agentId,proto3" json:"agent_id,omitempty"`
	// session_token is the token from the latest RegisterResponse.
	SessionToken  string `protobuf:"bytes,2,opt,name=session_token,json=sessionToken,proto3" json:"session_token,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *SessionOpen) Reset() {
	*x = SessionOpen{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[6]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *SessionOpen) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*SessionOpen) ProtoMessage() {}

func (x *SessionOpen) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[6]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use SessionOpen.ProtoReflect.Descriptor instead.
func (*SessionOpen) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{6}
}

func (x *SessionOpen) GetAgentId() string {
	if x != nil {
		return x.AgentId
	}
	return ""
}

func (x *SessionOpen) GetSessionToken() string {
	if x != nil {
		return x.SessionToken
	}
	return ""
}

// Heartbeat renews the session and reports the agent state. The agent sends
// one per heartbeat interval and one at once after every state change.
type Heartbeat struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// sequence increases by one for every heartbeat of the session, starting at 1.
	Sequence uint64 `protobuf:"varint,1,opt,name=sequence,proto3" json:"sequence,omitempty"`
	// state is the current agent state.
	State AgentState `protobuf:"varint,2,opt,name=state,proto3,enum=fps.agent.v1.AgentState" json:"state,omitempty"`
	// plan_id names the loaded plan, or is empty in AGENT_STATE_IDLE.
	PlanId string `protobuf:"bytes,3,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// phase is the name of the current load phase while running.
	Phase string `protobuf:"bytes,4,opt,name=phase,proto3" json:"phase,omitempty"`
	// agent_time is the agent clock, which lets the controller estimate skew
	// before it sets StartCommand.start_at.
	AgentTime *timestamppb.Timestamp `protobuf:"bytes,5,opt,name=agent_time,json=agentTime,proto3" json:"agent_time,omitempty"`
	// message explains AGENT_STATE_FAILED in one sentence.
	Message string `protobuf:"bytes,6,opt,name=message,proto3" json:"message,omitempty"`
	// run_backend is the backend that started the loaded plan, which can differ
	// from Capabilities.selected_backend: an agent that nobody forced to a
	// backend may run a plan that its AF_XDP datapath refuses on the kernel
	// backend. It is BACKEND_UNSPECIFIED until the agent has started the plan
	// (while plan_id is empty, and in AGENT_STATE_PREPARED), and for an agent of
	// 0.2.6 or earlier. Once the plan has started, every heartbeat carries it
	// until the plan is released, also in AGENT_STATE_STOPPED and
	// AGENT_STATE_FAILED, so a controller that missed one heartbeat or
	// reconnected learns it again. Added in 0.2.7.
	RunBackend Backend `protobuf:"varint,7,opt,name=run_backend,json=runBackend,proto3,enum=fps.agent.v1.Backend" json:"run_backend,omitempty"`
	// run_ports lists the ports that the started plan bound, one entry for each
	// PortBinding of the plan in plan order, with the XDP mode that the sockets
	// really bound in. It is empty on the same terms as run_backend. Added in
	// 0.2.7.
	RunPorts []*RunPort `protobuf:"bytes,8,rep,name=run_ports,json=runPorts,proto3" json:"run_ports,omitempty"`
	// failure_samples say what the first failed sessions of the loaded plan saw,
	// at most 24 kinds. It is empty on the same terms as run_backend, and while
	// no session has failed. Once a kind is there, every later heartbeat of the
	// plan carries it, with a count that only grows, so the newest heartbeat
	// replaces the earlier ones. Added in 0.2.16.
	FailureSamples []*FailureSample `protobuf:"bytes,9,rep,name=failure_samples,json=failureSamples,proto3" json:"failure_samples,omitempty"`
	unknownFields  protoimpl.UnknownFields
	sizeCache      protoimpl.SizeCache
}

func (x *Heartbeat) Reset() {
	*x = Heartbeat{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[7]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *Heartbeat) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*Heartbeat) ProtoMessage() {}

func (x *Heartbeat) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[7]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use Heartbeat.ProtoReflect.Descriptor instead.
func (*Heartbeat) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{7}
}

func (x *Heartbeat) GetSequence() uint64 {
	if x != nil {
		return x.Sequence
	}
	return 0
}

func (x *Heartbeat) GetState() AgentState {
	if x != nil {
		return x.State
	}
	return AgentState_AGENT_STATE_UNSPECIFIED
}

func (x *Heartbeat) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *Heartbeat) GetPhase() string {
	if x != nil {
		return x.Phase
	}
	return ""
}

func (x *Heartbeat) GetAgentTime() *timestamppb.Timestamp {
	if x != nil {
		return x.AgentTime
	}
	return nil
}

func (x *Heartbeat) GetMessage() string {
	if x != nil {
		return x.Message
	}
	return ""
}

func (x *Heartbeat) GetRunBackend() Backend {
	if x != nil {
		return x.RunBackend
	}
	return Backend_BACKEND_UNSPECIFIED
}

func (x *Heartbeat) GetRunPorts() []*RunPort {
	if x != nil {
		return x.RunPorts
	}
	return nil
}

func (x *Heartbeat) GetFailureSamples() []*FailureSample {
	if x != nil {
		return x.FailureSamples
	}
	return nil
}

// FailureSample is one kind of failure of one mix entry: the same action of the
// same side with the same reason. Each worker of the agent runs one side
// and looks at its first 32 failed sessions, and the agent keeps at most 8 kinds
// for a mix entry, so count says how the first failures divide and not how many
// sessions failed. The counter sessions.failed says that.
type FailureSample struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// mix_entry is the id of the mix entry, MixEntry.id.
	MixEntry string `protobuf:"bytes,1,opt,name=mix_entry,json=mixEntry,proto3" json:"mix_entry,omitempty"`
	// scenario is the scenario ref of the entry, such as web/visit.
	Scenario string `protobuf:"bytes,2,opt,name=scenario,proto3" json:"scenario,omitempty"`
	// flow is the id of the flow that failed.
	Flow string `protobuf:"bytes,3,opt,name=flow,proto3" json:"flow,omitempty"`
	// side is client or server, the value of the metric label side.
	Side string `protobuf:"bytes,4,opt,name=side,proto3" json:"side,omitempty"`
	// action is the place of the failing action in the program of the side, such
	// as "action 3: loop: action 1: assert". Actions count from 1.
	Action string `protobuf:"bytes,5,opt,name=action,proto3" json:"action,omitempty"`
	// reason is a value of the metric label reason.
	Reason string `protobuf:"bytes,6,opt,name=reason,proto3" json:"reason,omitempty"`
	// detail is one line of at most 400 bytes that says what the first failure
	// of the kind saw. It can hold text of the scenario, the values that an
	// assert compared, and up to 64 bytes that the peer sent, with the bytes
	// outside printable ASCII escaped, so a reader shows it as text and never as
	// markup.
	Detail string `protobuf:"bytes,7,opt,name=detail,proto3" json:"detail,omitempty"`
	// count is how many of the failures that the agent looked at are of the kind.
	Count         uint32 `protobuf:"varint,8,opt,name=count,proto3" json:"count,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *FailureSample) Reset() {
	*x = FailureSample{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[8]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *FailureSample) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*FailureSample) ProtoMessage() {}

func (x *FailureSample) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[8]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use FailureSample.ProtoReflect.Descriptor instead.
func (*FailureSample) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{8}
}

func (x *FailureSample) GetMixEntry() string {
	if x != nil {
		return x.MixEntry
	}
	return ""
}

func (x *FailureSample) GetScenario() string {
	if x != nil {
		return x.Scenario
	}
	return ""
}

func (x *FailureSample) GetFlow() string {
	if x != nil {
		return x.Flow
	}
	return ""
}

func (x *FailureSample) GetSide() string {
	if x != nil {
		return x.Side
	}
	return ""
}

func (x *FailureSample) GetAction() string {
	if x != nil {
		return x.Action
	}
	return ""
}

func (x *FailureSample) GetReason() string {
	if x != nil {
		return x.Reason
	}
	return ""
}

func (x *FailureSample) GetDetail() string {
	if x != nil {
		return x.Detail
	}
	return ""
}

func (x *FailureSample) GetCount() uint32 {
	if x != nil {
		return x.Count
	}
	return 0
}

// RunPort reports one port of a plan that has started.
type RunPort struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the port name of the plan, PortBinding.name.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// interface_name is the local interface, PortBinding.interface_name, which is
	// PortInfo.name in the capabilities of the agent.
	InterfaceName string `protobuf:"bytes,2,opt,name=interface_name,json=interfaceName,proto3" json:"interface_name,omitempty"`
	// xdp_mode is the XDP mode that the port runs in, as the agent read it from
	// the bound sockets, and it is XDP_MODE_UNSPECIFIED when Heartbeat.run_backend
	// is not BACKEND_AF_XDP. A port with queues in more than one mode reports the
	// slowest of them, in the order XDP_MODE_GENERIC, XDP_MODE_NATIVE,
	// XDP_MODE_ZERO_COPY. Unlike PortInfo.xdp_driver_mode, it is what the run
	// measured and not a hint of the driver table.
	XdpMode       XdpMode `protobuf:"varint,3,opt,name=xdp_mode,json=xdpMode,proto3,enum=fps.agent.v1.XdpMode" json:"xdp_mode,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *RunPort) Reset() {
	*x = RunPort{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[9]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *RunPort) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*RunPort) ProtoMessage() {}

func (x *RunPort) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[9]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use RunPort.ProtoReflect.Descriptor instead.
func (*RunPort) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{9}
}

func (x *RunPort) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *RunPort) GetInterfaceName() string {
	if x != nil {
		return x.InterfaceName
	}
	return ""
}

func (x *RunPort) GetXdpMode() XdpMode {
	if x != nil {
		return x.XdpMode
	}
	return XdpMode_XDP_MODE_UNSPECIFIED
}

// HeartbeatAck answers one heartbeat, so the agent detects a silent controller.
type HeartbeatAck struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// sequence echoes Heartbeat.sequence.
	Sequence uint64 `protobuf:"varint,1,opt,name=sequence,proto3" json:"sequence,omitempty"`
	// controller_time is the controller clock when it sent the acknowledgement.
	ControllerTime *timestamppb.Timestamp `protobuf:"bytes,2,opt,name=controller_time,json=controllerTime,proto3" json:"controller_time,omitempty"`
	unknownFields  protoimpl.UnknownFields
	sizeCache      protoimpl.SizeCache
}

func (x *HeartbeatAck) Reset() {
	*x = HeartbeatAck{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[10]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *HeartbeatAck) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*HeartbeatAck) ProtoMessage() {}

func (x *HeartbeatAck) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[10]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use HeartbeatAck.ProtoReflect.Descriptor instead.
func (*HeartbeatAck) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{10}
}

func (x *HeartbeatAck) GetSequence() uint64 {
	if x != nil {
		return x.Sequence
	}
	return 0
}

func (x *HeartbeatAck) GetControllerTime() *timestamppb.Timestamp {
	if x != nil {
		return x.ControllerTime
	}
	return nil
}

// PrepareCommand carries the plan for this agent.
type PrepareCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan is the compiled plan.
	Plan *Plan `protobuf:"bytes,1,opt,name=plan,proto3" json:"plan,omitempty"`
	// counter_interval is the snapshot period of the run. When absent, the
	// agent uses one second.
	CounterInterval *durationpb.Duration `protobuf:"bytes,2,opt,name=counter_interval,json=counterInterval,proto3" json:"counter_interval,omitempty"`
	// per_worker requests one snapshot per worker in place of one aggregate
	// snapshot per interval.
	PerWorker bool `protobuf:"varint,3,opt,name=per_worker,json=perWorker,proto3" json:"per_worker,omitempty"`
	// module_trees proves the manifests of modules of the plan, so that an agent
	// can run a module that is not in its directory. The agent uses an entry only
	// when its directory does not hold the tree that ModuleRef.digest names. Only
	// for an agent with Capabilities.takes_modules. The controller leaves a module
	// out that has an extension.wasm or whose entry is larger than 1 MiB. Added in
	// 0.2.17.
	ModuleTrees   []*ModuleTree `protobuf:"bytes,4,rep,name=module_trees,json=moduleTrees,proto3" json:"module_trees,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *PrepareCommand) Reset() {
	*x = PrepareCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[11]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *PrepareCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*PrepareCommand) ProtoMessage() {}

func (x *PrepareCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[11]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use PrepareCommand.ProtoReflect.Descriptor instead.
func (*PrepareCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{11}
}

func (x *PrepareCommand) GetPlan() *Plan {
	if x != nil {
		return x.Plan
	}
	return nil
}

func (x *PrepareCommand) GetCounterInterval() *durationpb.Duration {
	if x != nil {
		return x.CounterInterval
	}
	return nil
}

func (x *PrepareCommand) GetPerWorker() bool {
	if x != nil {
		return x.PerWorker
	}
	return false
}

func (x *PrepareCommand) GetModuleTrees() []*ModuleTree {
	if x != nil {
		return x.ModuleTrees
	}
	return nil
}

// ModuleTree is what an agent needs of a module that has no extension.wasm and
// no native functions: its manifest, and the proof that the manifest belongs to
// the tree that the plan names. The scenario sources are in the plan. Added in
// 0.2.17.
type ModuleTree struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// digest is ModuleRef.digest of the module that the entry serves.
	Digest string `protobuf:"bytes,1,opt,name=digest,proto3" json:"digest,omitempty"`
	// files is the text that plan rule 1 of contracts/README.md hashes: one line
	// "<sha256 hex>  <relative POSIX path>\n" for each file, in the order of the
	// bytes of the path. The agent checks that its SHA-256 is digest, and that
	// the SHA-256 of manifest is in the line of manifest.yaml. It refuses an entry
	// whose files name an extension.wasm.
	Files string `protobuf:"bytes,2,opt,name=files,proto3" json:"files,omitempty"`
	// manifest holds the bytes of manifest.yaml.
	Manifest      []byte `protobuf:"bytes,3,opt,name=manifest,proto3" json:"manifest,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *ModuleTree) Reset() {
	*x = ModuleTree{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[12]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *ModuleTree) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*ModuleTree) ProtoMessage() {}

func (x *ModuleTree) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[12]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use ModuleTree.ProtoReflect.Descriptor instead.
func (*ModuleTree) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{12}
}

func (x *ModuleTree) GetDigest() string {
	if x != nil {
		return x.Digest
	}
	return ""
}

func (x *ModuleTree) GetFiles() string {
	if x != nil {
		return x.Files
	}
	return ""
}

func (x *ModuleTree) GetManifest() []byte {
	if x != nil {
		return x.Manifest
	}
	return nil
}

// StartCommand starts a prepared plan.
type StartCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the prepared plan.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// start_at is the agent clock time at which the first phase begins. When
	// absent, the run starts at once.
	StartAt       *timestamppb.Timestamp `protobuf:"bytes,2,opt,name=start_at,json=startAt,proto3" json:"start_at,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *StartCommand) Reset() {
	*x = StartCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[13]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StartCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StartCommand) ProtoMessage() {}

func (x *StartCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[13]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StartCommand.ProtoReflect.Descriptor instead.
func (*StartCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{13}
}

func (x *StartCommand) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *StartCommand) GetStartAt() *timestamppb.Timestamp {
	if x != nil {
		return x.StartAt
	}
	return nil
}

// StopCommand stops a run.
type StopCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the plan to stop.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// mode selects a ramp down or an abort.
	Mode StopMode `protobuf:"varint,2,opt,name=mode,proto3,enum=fps.agent.v1.StopMode" json:"mode,omitempty"`
	// drain_timeout bounds a ramp down. Sessions still open afterwards are
	// reset. When absent, the agent uses ten seconds.
	DrainTimeout  *durationpb.Duration `protobuf:"bytes,3,opt,name=drain_timeout,json=drainTimeout,proto3" json:"drain_timeout,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *StopCommand) Reset() {
	*x = StopCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[14]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StopCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StopCommand) ProtoMessage() {}

func (x *StopCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[14]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StopCommand.ProtoReflect.Descriptor instead.
func (*StopCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{14}
}

func (x *StopCommand) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *StopCommand) GetMode() StopMode {
	if x != nil {
		return x.Mode
	}
	return StopMode_STOP_MODE_UNSPECIFIED
}

func (x *StopCommand) GetDrainTimeout() *durationpb.Duration {
	if x != nil {
		return x.DrainTimeout
	}
	return nil
}

// UpdateRatesCommand changes the steady state targets of a running plan, so
// the controller can correct the mix while the load phases run. It is valid
// only in AGENT_STATE_RUNNING and otherwise fails with
// ERROR_CODE_FAILED_PRECONDITION. A command that names an unknown mix entry,
// names an entry twice, gives a target of the wrong kind for the load
// objective, or gives a target below zero fails with
// ERROR_CODE_INVALID_ARGUMENT, and then the agent applies none of its
// updates. A plan_id that does not name the loaded plan fails with
// ERROR_CODE_NOT_FOUND. A mix entry that the command does not name keeps its
// target.
type UpdateRatesCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the running plan.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// rates lists the new targets, one per mix entry to change.
	Rates         []*RateUpdate `protobuf:"bytes,2,rep,name=rates,proto3" json:"rates,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *UpdateRatesCommand) Reset() {
	*x = UpdateRatesCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[15]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *UpdateRatesCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*UpdateRatesCommand) ProtoMessage() {}

func (x *UpdateRatesCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[15]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use UpdateRatesCommand.ProtoReflect.Descriptor instead.
func (*UpdateRatesCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{15}
}

func (x *UpdateRatesCommand) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *UpdateRatesCommand) GetRates() []*RateUpdate {
	if x != nil {
		return x.Rates
	}
	return nil
}

// RateUpdate is the new steady state target of one mix entry on one agent.
// The target replaces the sum of the WorkerRate values of the entry over all
// workers, and the agent divides it among its workers in proportion to their
// current WorkerRate values. The load phases keep scaling the new target as
// they scaled the old one.
type RateUpdate struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// mix_entry names a MixEntry of the plan.
	MixEntry string `protobuf:"bytes,1,opt,name=mix_entry,json=mixEntry,proto3" json:"mix_entry,omitempty"`
	// target is the rate or the concurrency, as the load objective requires.
	//
	// Types that are valid to be assigned to Target:
	//
	//	*RateUpdate_SessionsPerSecond
	//	*RateUpdate_ConcurrentSessions
	Target        isRateUpdate_Target `protobuf_oneof:"target"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *RateUpdate) Reset() {
	*x = RateUpdate{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[16]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *RateUpdate) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*RateUpdate) ProtoMessage() {}

func (x *RateUpdate) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[16]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use RateUpdate.ProtoReflect.Descriptor instead.
func (*RateUpdate) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{16}
}

func (x *RateUpdate) GetMixEntry() string {
	if x != nil {
		return x.MixEntry
	}
	return ""
}

func (x *RateUpdate) GetTarget() isRateUpdate_Target {
	if x != nil {
		return x.Target
	}
	return nil
}

func (x *RateUpdate) GetSessionsPerSecond() float64 {
	if x != nil {
		if x, ok := x.Target.(*RateUpdate_SessionsPerSecond); ok {
			return x.SessionsPerSecond
		}
	}
	return 0
}

func (x *RateUpdate) GetConcurrentSessions() uint32 {
	if x != nil {
		if x, ok := x.Target.(*RateUpdate_ConcurrentSessions); ok {
			return x.ConcurrentSessions
		}
	}
	return 0
}

type isRateUpdate_Target interface {
	isRateUpdate_Target()
}

type RateUpdate_SessionsPerSecond struct {
	// sessions_per_second is the session open rate of the whole agent.
	SessionsPerSecond float64 `protobuf:"fixed64,2,opt,name=sessions_per_second,json=sessionsPerSecond,proto3,oneof"`
}

type RateUpdate_ConcurrentSessions struct {
	// concurrent_sessions is the number of sessions kept open on the whole agent.
	ConcurrentSessions uint32 `protobuf:"varint,3,opt,name=concurrent_sessions,json=concurrentSessions,proto3,oneof"`
}

func (*RateUpdate_SessionsPerSecond) isRateUpdate_Target() {}

func (*RateUpdate_ConcurrentSessions) isRateUpdate_Target() {}

// StartCaptureCommand starts a packet capture of one capture identifier. It is
// valid only in AGENT_STATE_RUNNING and otherwise fails with
// ERROR_CODE_FAILED_PRECONDITION, as does a capture_id that is already in use
// in the plan. An unknown port, an empty capture_id, or a filter that the
// agent cannot compile fails with ERROR_CODE_INVALID_ARGUMENT. An agent
// without capture support fails with ERROR_CODE_UNIMPLEMENTED. A capture ends
// at StopCaptureCommand, at one of its limits, or when the run ends.
type StartCaptureCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the running plan.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// capture_id names the capture within the plan. The controller chooses it.
	CaptureId string `protobuf:"bytes,2,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	// port is the name of a PortBinding of the plan, or is empty to capture on
	// every port of the plan.
	Port string `protobuf:"bytes,3,opt,name=port,proto3" json:"port,omitempty"`
	// filter is a Berkeley Packet Filter expression in pcap-filter syntax, or is
	// empty to capture every packet.
	Filter string `protobuf:"bytes,4,opt,name=filter,proto3" json:"filter,omitempty"`
	// snap_length is the number of bytes to keep of each packet, or zero to keep
	// whole packets.
	SnapLength uint32 `protobuf:"varint,5,opt,name=snap_length,json=snapLength,proto3" json:"snap_length,omitempty"`
	// max_bytes ends the capture after this many captured bytes, or is zero for
	// no byte limit.
	MaxBytes uint64 `protobuf:"varint,6,opt,name=max_bytes,json=maxBytes,proto3" json:"max_bytes,omitempty"`
	// max_duration ends the capture after this time, or is absent for no time
	// limit.
	MaxDuration *durationpb.Duration `protobuf:"bytes,7,opt,name=max_duration,json=maxDuration,proto3" json:"max_duration,omitempty"`
	// export_tls_keys asks the agent to put the TLS key log lines of the
	// captured sessions into the file. When
	// false, or when an agent of version 0.2.2 or earlier skips the field, the
	// agent decides on its own whether the lines are in the file.
	ExportTlsKeys bool `protobuf:"varint,8,opt,name=export_tls_keys,json=exportTlsKeys,proto3" json:"export_tls_keys,omitempty"`
	// max_session_bytes is the most payload bytes that the capture records of
	// each session, both directions together, or is zero for the 1048576 bytes
	// of earlier versions. A value above 33554432 fails with
	// ERROR_CODE_INVALID_ARGUMENT. The memory for sessions that are not yet
	// written does not grow with the value, so a larger one can lose more
	// sessions to StopCaptureResult.dropped_memory. The writer holds one more
	// copy of the session that it writes.
	MaxSessionBytes uint64 `protobuf:"varint,9,opt,name=max_session_bytes,json=maxSessionBytes,proto3" json:"max_session_bytes,omitempty"`
	unknownFields   protoimpl.UnknownFields
	sizeCache       protoimpl.SizeCache
}

func (x *StartCaptureCommand) Reset() {
	*x = StartCaptureCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[17]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StartCaptureCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StartCaptureCommand) ProtoMessage() {}

func (x *StartCaptureCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[17]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StartCaptureCommand.ProtoReflect.Descriptor instead.
func (*StartCaptureCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{17}
}

func (x *StartCaptureCommand) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *StartCaptureCommand) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

func (x *StartCaptureCommand) GetPort() string {
	if x != nil {
		return x.Port
	}
	return ""
}

func (x *StartCaptureCommand) GetFilter() string {
	if x != nil {
		return x.Filter
	}
	return ""
}

func (x *StartCaptureCommand) GetSnapLength() uint32 {
	if x != nil {
		return x.SnapLength
	}
	return 0
}

func (x *StartCaptureCommand) GetMaxBytes() uint64 {
	if x != nil {
		return x.MaxBytes
	}
	return 0
}

func (x *StartCaptureCommand) GetMaxDuration() *durationpb.Duration {
	if x != nil {
		return x.MaxDuration
	}
	return nil
}

func (x *StartCaptureCommand) GetExportTlsKeys() bool {
	if x != nil {
		return x.ExportTlsKeys
	}
	return false
}

func (x *StartCaptureCommand) GetMaxSessionBytes() uint64 {
	if x != nil {
		return x.MaxSessionBytes
	}
	return 0
}

// StopCaptureCommand ends one capture. A capture that already ended at a limit
// or at the end of the run still answers with its result, so the command is
// idempotent. An unknown capture_id fails with ERROR_CODE_NOT_FOUND.
type StopCaptureCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the plan.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// capture_id names the capture to stop.
	CaptureId     string `protobuf:"bytes,2,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *StopCaptureCommand) Reset() {
	*x = StopCaptureCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[18]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StopCaptureCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StopCaptureCommand) ProtoMessage() {}

func (x *StopCaptureCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[18]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StopCaptureCommand.ProtoReflect.Descriptor instead.
func (*StopCaptureCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{18}
}

func (x *StopCaptureCommand) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *StopCaptureCommand) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

// FetchCaptureCommand asks the agent to upload the file of a finished capture
// with UploadCapture, from start_offset on. A capture is finished once its
// StopCaptureResult exists, whether StopCaptureCommand, a limit, or the end of
// the run ended it. The agent answers at once with FetchCaptureResult, without
// waiting for the transfer, and then opens UploadCapture with the same
// transfer_id. An unknown plan_id or capture_id, or a file that the agent
// removed, fails with ERROR_CODE_NOT_FOUND. A capture that has not ended fails
// with ERROR_CODE_FAILED_PRECONDITION, a start_offset above the size of the
// file or a malformed transfer_id fails with ERROR_CODE_INVALID_ARGUMENT, and
// an agent that already serves a transfer fails with
// ERROR_CODE_RESOURCE_EXHAUSTED. An agent without the transfer fails with
// ERROR_CODE_UNIMPLEMENTED. The command is valid in every agent state that
// holds the plan, and it leaves the agent state unchanged. The controller
// repeats the command with a new transfer_id and the offset it holds to resume
// an interrupted transfer. The file stays the same, so the digest of
// StopCaptureResult covers the whole file for every attempt.
type FetchCaptureCommand struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the plan of the capture.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// capture_id names the finished capture.
	CaptureId string `protobuf:"bytes,2,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	// start_offset is the offset of the first byte to send. It is zero for a
	// whole file, and it equals the number of bytes that the controller holds
	// to resume. An offset equal to the size of the file sends no chunk.
	StartOffset uint64 `protobuf:"varint,3,opt,name=start_offset,json=startOffset,proto3" json:"start_offset,omitempty"`
	// transfer_id is chosen by the controller, is used once, and authorizes one
	// UploadCapture call. It has 1 to 128 letters, digits, dots, underscores,
	// and hyphens.
	TransferId string `protobuf:"bytes,4,opt,name=transfer_id,json=transferId,proto3" json:"transfer_id,omitempty"`
	// max_chunk_bytes is the largest chunk that the controller accepts, or zero
	// for the default of 262144 bytes. The agent sends chunks of at most
	// min(max_chunk_bytes, 262144) bytes, so no chunk exceeds 256 KiB.
	MaxChunkBytes uint32 `protobuf:"varint,5,opt,name=max_chunk_bytes,json=maxChunkBytes,proto3" json:"max_chunk_bytes,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *FetchCaptureCommand) Reset() {
	*x = FetchCaptureCommand{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[19]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *FetchCaptureCommand) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*FetchCaptureCommand) ProtoMessage() {}

func (x *FetchCaptureCommand) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[19]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use FetchCaptureCommand.ProtoReflect.Descriptor instead.
func (*FetchCaptureCommand) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{19}
}

func (x *FetchCaptureCommand) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *FetchCaptureCommand) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

func (x *FetchCaptureCommand) GetStartOffset() uint64 {
	if x != nil {
		return x.StartOffset
	}
	return 0
}

func (x *FetchCaptureCommand) GetTransferId() string {
	if x != nil {
		return x.TransferId
	}
	return ""
}

func (x *FetchCaptureCommand) GetMaxChunkBytes() uint32 {
	if x != nil {
		return x.MaxChunkBytes
	}
	return 0
}

// FetchCaptureResult confirms that the agent will upload the capture.
type FetchCaptureResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// capture_id echoes the capture identifier.
	CaptureId string `protobuf:"bytes,1,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	// transfer_id echoes the transfer identifier, which the agent now uses in
	// UploadCaptureOpen.
	TransferId string `protobuf:"bytes,2,opt,name=transfer_id,json=transferId,proto3" json:"transfer_id,omitempty"`
	// total_bytes is the size of the whole file, which equals
	// StopCaptureResult.bytes.
	TotalBytes uint64 `protobuf:"varint,3,opt,name=total_bytes,json=totalBytes,proto3" json:"total_bytes,omitempty"`
	// digest is the digest of the whole file, which equals
	// StopCaptureResult.digest.
	Digest string `protobuf:"bytes,4,opt,name=digest,proto3" json:"digest,omitempty"`
	// chunk_bytes is the largest chunk that the agent will send, at most 262144.
	ChunkBytes    uint32 `protobuf:"varint,5,opt,name=chunk_bytes,json=chunkBytes,proto3" json:"chunk_bytes,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *FetchCaptureResult) Reset() {
	*x = FetchCaptureResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[20]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *FetchCaptureResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*FetchCaptureResult) ProtoMessage() {}

func (x *FetchCaptureResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[20]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use FetchCaptureResult.ProtoReflect.Descriptor instead.
func (*FetchCaptureResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{20}
}

func (x *FetchCaptureResult) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

func (x *FetchCaptureResult) GetTransferId() string {
	if x != nil {
		return x.TransferId
	}
	return ""
}

func (x *FetchCaptureResult) GetTotalBytes() uint64 {
	if x != nil {
		return x.TotalBytes
	}
	return 0
}

func (x *FetchCaptureResult) GetDigest() string {
	if x != nil {
		return x.Digest
	}
	return ""
}

func (x *FetchCaptureResult) GetChunkBytes() uint32 {
	if x != nil {
		return x.ChunkBytes
	}
	return 0
}

// UploadCaptureRequest is one message of the UploadCapture stream.
type UploadCaptureRequest struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// body holds exactly one message. The first request is open, the last is
	// end, and every request between them is a chunk.
	//
	// Types that are valid to be assigned to Body:
	//
	//	*UploadCaptureRequest_Open
	//	*UploadCaptureRequest_Chunk
	//	*UploadCaptureRequest_End
	Body          isUploadCaptureRequest_Body `protobuf_oneof:"body"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *UploadCaptureRequest) Reset() {
	*x = UploadCaptureRequest{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[21]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *UploadCaptureRequest) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*UploadCaptureRequest) ProtoMessage() {}

func (x *UploadCaptureRequest) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[21]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use UploadCaptureRequest.ProtoReflect.Descriptor instead.
func (*UploadCaptureRequest) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{21}
}

func (x *UploadCaptureRequest) GetBody() isUploadCaptureRequest_Body {
	if x != nil {
		return x.Body
	}
	return nil
}

func (x *UploadCaptureRequest) GetOpen() *UploadCaptureOpen {
	if x != nil {
		if x, ok := x.Body.(*UploadCaptureRequest_Open); ok {
			return x.Open
		}
	}
	return nil
}

func (x *UploadCaptureRequest) GetChunk() *CaptureChunk {
	if x != nil {
		if x, ok := x.Body.(*UploadCaptureRequest_Chunk); ok {
			return x.Chunk
		}
	}
	return nil
}

func (x *UploadCaptureRequest) GetEnd() *CaptureEnd {
	if x != nil {
		if x, ok := x.Body.(*UploadCaptureRequest_End); ok {
			return x.End
		}
	}
	return nil
}

type isUploadCaptureRequest_Body interface {
	isUploadCaptureRequest_Body()
}

type UploadCaptureRequest_Open struct {
	// open binds the call to one transfer and must be first.
	Open *UploadCaptureOpen `protobuf:"bytes,1,opt,name=open,proto3,oneof"`
}

type UploadCaptureRequest_Chunk struct {
	// chunk carries a part of the file.
	Chunk *CaptureChunk `protobuf:"bytes,2,opt,name=chunk,proto3,oneof"`
}

type UploadCaptureRequest_End struct {
	// end closes the transfer and must be last.
	End *CaptureEnd `protobuf:"bytes,3,opt,name=end,proto3,oneof"`
}

func (*UploadCaptureRequest_Open) isUploadCaptureRequest_Body() {}

func (*UploadCaptureRequest_Chunk) isUploadCaptureRequest_Body() {}

func (*UploadCaptureRequest_End) isUploadCaptureRequest_Body() {}

// UploadCaptureOpen binds an UploadCapture call to the command that asked for it.
type UploadCaptureOpen struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// transfer_id is FetchCaptureCommand.transfer_id.
	TransferId string `protobuf:"bytes,1,opt,name=transfer_id,json=transferId,proto3" json:"transfer_id,omitempty"`
	// session_token is the token of the Session that carried the command.
	SessionToken string `protobuf:"bytes,2,opt,name=session_token,json=sessionToken,proto3" json:"session_token,omitempty"`
	// capture_id echoes FetchCaptureCommand.capture_id.
	CaptureId string `protobuf:"bytes,3,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	// start_offset echoes FetchCaptureCommand.start_offset, which is the offset
	// of the first chunk.
	StartOffset   uint64 `protobuf:"varint,4,opt,name=start_offset,json=startOffset,proto3" json:"start_offset,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *UploadCaptureOpen) Reset() {
	*x = UploadCaptureOpen{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[22]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *UploadCaptureOpen) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*UploadCaptureOpen) ProtoMessage() {}

func (x *UploadCaptureOpen) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[22]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use UploadCaptureOpen.ProtoReflect.Descriptor instead.
func (*UploadCaptureOpen) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{22}
}

func (x *UploadCaptureOpen) GetTransferId() string {
	if x != nil {
		return x.TransferId
	}
	return ""
}

func (x *UploadCaptureOpen) GetSessionToken() string {
	if x != nil {
		return x.SessionToken
	}
	return ""
}

func (x *UploadCaptureOpen) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

func (x *UploadCaptureOpen) GetStartOffset() uint64 {
	if x != nil {
		return x.StartOffset
	}
	return 0
}

// CaptureChunk is one part of a capture file. The agent sends at most 262144
// bytes of data per chunk, and the chunks of a call cover the file from
// start_offset to its end without gap or overlap.
type CaptureChunk struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// offset is the position of the first byte of data in the file. The first
	// chunk has offset equal to start_offset, and every later chunk has the
	// offset of the previous chunk plus the length of its data.
	Offset uint64 `protobuf:"varint,1,opt,name=offset,proto3" json:"offset,omitempty"`
	// data holds 1 to 262144 bytes of the file.
	Data          []byte `protobuf:"bytes,2,opt,name=data,proto3" json:"data,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *CaptureChunk) Reset() {
	*x = CaptureChunk{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[23]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *CaptureChunk) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*CaptureChunk) ProtoMessage() {}

func (x *CaptureChunk) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[23]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use CaptureChunk.ProtoReflect.Descriptor instead.
func (*CaptureChunk) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{23}
}

func (x *CaptureChunk) GetOffset() uint64 {
	if x != nil {
		return x.Offset
	}
	return 0
}

func (x *CaptureChunk) GetData() []byte {
	if x != nil {
		return x.Data
	}
	return nil
}

// CaptureEnd closes a transfer. The controller checks it against what it
// received.
type CaptureEnd struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// total_bytes is the size of the whole file. The last chunk ends at this
	// offset.
	TotalBytes uint64 `protobuf:"varint,1,opt,name=total_bytes,json=totalBytes,proto3" json:"total_bytes,omitempty"`
	// digest is sha256:<64 lowercase hex> over the whole file, which equals
	// StopCaptureResult.digest. It covers the file and not the bytes of this
	// call, so a controller that resumed checks the bytes of every attempt
	// together.
	Digest        string `protobuf:"bytes,2,opt,name=digest,proto3" json:"digest,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *CaptureEnd) Reset() {
	*x = CaptureEnd{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[24]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *CaptureEnd) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*CaptureEnd) ProtoMessage() {}

func (x *CaptureEnd) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[24]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use CaptureEnd.ProtoReflect.Descriptor instead.
func (*CaptureEnd) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{24}
}

func (x *CaptureEnd) GetTotalBytes() uint64 {
	if x != nil {
		return x.TotalBytes
	}
	return 0
}

func (x *CaptureEnd) GetDigest() string {
	if x != nil {
		return x.Digest
	}
	return ""
}

// UploadCaptureResponse is the controller answer to a finished transfer.
type UploadCaptureResponse struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// received_offset is the offset after the last byte that the controller
	// holds, which equals total_bytes when the file is complete.
	ReceivedOffset uint64 `protobuf:"varint,1,opt,name=received_offset,json=receivedOffset,proto3" json:"received_offset,omitempty"`
	// verified is true when the controller holds the whole file and its digest
	// equals CaptureEnd.digest.
	Verified      bool `protobuf:"varint,2,opt,name=verified,proto3" json:"verified,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *UploadCaptureResponse) Reset() {
	*x = UploadCaptureResponse{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[25]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *UploadCaptureResponse) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*UploadCaptureResponse) ProtoMessage() {}

func (x *UploadCaptureResponse) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[25]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use UploadCaptureResponse.ProtoReflect.Descriptor instead.
func (*UploadCaptureResponse) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{25}
}

func (x *UploadCaptureResponse) GetReceivedOffset() uint64 {
	if x != nil {
		return x.ReceivedOffset
	}
	return 0
}

func (x *UploadCaptureResponse) GetVerified() bool {
	if x != nil {
		return x.Verified
	}
	return false
}

// CommandResult answers one command. Exactly one of error and result is set.
type CommandResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// command_id echoes SessionResponse.command_id.
	CommandId uint64 `protobuf:"varint,1,opt,name=command_id,json=commandId,proto3" json:"command_id,omitempty"`
	// error is set when the command failed. The agent state is then unchanged,
	// except for ERROR_CODE_INTERNAL, which moves the agent to AGENT_STATE_FAILED.
	Error *CommandError `protobuf:"bytes,2,opt,name=error,proto3" json:"error,omitempty"`
	// result holds the outcome of a command that succeeded.
	//
	// Types that are valid to be assigned to Result:
	//
	//	*CommandResult_Prepare
	//	*CommandResult_Start
	//	*CommandResult_Stop
	//	*CommandResult_UpdateRates
	//	*CommandResult_StartCapture
	//	*CommandResult_StopCapture
	//	*CommandResult_FetchCapture
	Result        isCommandResult_Result `protobuf_oneof:"result"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *CommandResult) Reset() {
	*x = CommandResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[26]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *CommandResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*CommandResult) ProtoMessage() {}

func (x *CommandResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[26]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use CommandResult.ProtoReflect.Descriptor instead.
func (*CommandResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{26}
}

func (x *CommandResult) GetCommandId() uint64 {
	if x != nil {
		return x.CommandId
	}
	return 0
}

func (x *CommandResult) GetError() *CommandError {
	if x != nil {
		return x.Error
	}
	return nil
}

func (x *CommandResult) GetResult() isCommandResult_Result {
	if x != nil {
		return x.Result
	}
	return nil
}

func (x *CommandResult) GetPrepare() *PrepareResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_Prepare); ok {
			return x.Prepare
		}
	}
	return nil
}

func (x *CommandResult) GetStart() *StartResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_Start); ok {
			return x.Start
		}
	}
	return nil
}

func (x *CommandResult) GetStop() *StopResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_Stop); ok {
			return x.Stop
		}
	}
	return nil
}

func (x *CommandResult) GetUpdateRates() *UpdateRatesResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_UpdateRates); ok {
			return x.UpdateRates
		}
	}
	return nil
}

func (x *CommandResult) GetStartCapture() *StartCaptureResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_StartCapture); ok {
			return x.StartCapture
		}
	}
	return nil
}

func (x *CommandResult) GetStopCapture() *StopCaptureResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_StopCapture); ok {
			return x.StopCapture
		}
	}
	return nil
}

func (x *CommandResult) GetFetchCapture() *FetchCaptureResult {
	if x != nil {
		if x, ok := x.Result.(*CommandResult_FetchCapture); ok {
			return x.FetchCapture
		}
	}
	return nil
}

type isCommandResult_Result interface {
	isCommandResult_Result()
}

type CommandResult_Prepare struct {
	// prepare answers a PrepareCommand.
	Prepare *PrepareResult `protobuf:"bytes,3,opt,name=prepare,proto3,oneof"`
}

type CommandResult_Start struct {
	// start answers a StartCommand.
	Start *StartResult `protobuf:"bytes,4,opt,name=start,proto3,oneof"`
}

type CommandResult_Stop struct {
	// stop answers a StopCommand.
	Stop *StopResult `protobuf:"bytes,5,opt,name=stop,proto3,oneof"`
}

type CommandResult_UpdateRates struct {
	// update_rates answers an UpdateRatesCommand.
	UpdateRates *UpdateRatesResult `protobuf:"bytes,6,opt,name=update_rates,json=updateRates,proto3,oneof"`
}

type CommandResult_StartCapture struct {
	// start_capture answers a StartCaptureCommand.
	StartCapture *StartCaptureResult `protobuf:"bytes,7,opt,name=start_capture,json=startCapture,proto3,oneof"`
}

type CommandResult_StopCapture struct {
	// stop_capture answers a StopCaptureCommand.
	StopCapture *StopCaptureResult `protobuf:"bytes,8,opt,name=stop_capture,json=stopCapture,proto3,oneof"`
}

type CommandResult_FetchCapture struct {
	// fetch_capture answers a FetchCaptureCommand.
	FetchCapture *FetchCaptureResult `protobuf:"bytes,9,opt,name=fetch_capture,json=fetchCapture,proto3,oneof"`
}

func (*CommandResult_Prepare) isCommandResult_Result() {}

func (*CommandResult_Start) isCommandResult_Result() {}

func (*CommandResult_Stop) isCommandResult_Result() {}

func (*CommandResult_UpdateRates) isCommandResult_Result() {}

func (*CommandResult_StartCapture) isCommandResult_Result() {}

func (*CommandResult_StopCapture) isCommandResult_Result() {}

func (*CommandResult_FetchCapture) isCommandResult_Result() {}

// UpdateRatesResult confirms that the agent applied every rate update.
type UpdateRatesResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// applied_at is the agent clock time at which the new targets took effect.
	AppliedAt     *timestamppb.Timestamp `protobuf:"bytes,1,opt,name=applied_at,json=appliedAt,proto3" json:"applied_at,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *UpdateRatesResult) Reset() {
	*x = UpdateRatesResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[27]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *UpdateRatesResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*UpdateRatesResult) ProtoMessage() {}

func (x *UpdateRatesResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[27]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use UpdateRatesResult.ProtoReflect.Descriptor instead.
func (*UpdateRatesResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{27}
}

func (x *UpdateRatesResult) GetAppliedAt() *timestamppb.Timestamp {
	if x != nil {
		return x.AppliedAt
	}
	return nil
}

// StartCaptureResult confirms that the capture runs.
type StartCaptureResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// capture_id echoes the capture identifier.
	CaptureId string `protobuf:"bytes,1,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	// started_at is the agent clock time at which the capture began.
	StartedAt     *timestamppb.Timestamp `protobuf:"bytes,2,opt,name=started_at,json=startedAt,proto3" json:"started_at,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *StartCaptureResult) Reset() {
	*x = StartCaptureResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[28]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StartCaptureResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StartCaptureResult) ProtoMessage() {}

func (x *StartCaptureResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[28]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StartCaptureResult.ProtoReflect.Descriptor instead.
func (*StartCaptureResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{28}
}

func (x *StartCaptureResult) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

func (x *StartCaptureResult) GetStartedAt() *timestamppb.Timestamp {
	if x != nil {
		return x.StartedAt
	}
	return nil
}

// StopCaptureResult reports the end of one capture.
type StopCaptureResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// capture_id echoes the capture identifier.
	CaptureId string `protobuf:"bytes,1,opt,name=capture_id,json=captureId,proto3" json:"capture_id,omitempty"`
	// packets is the number of packets in the capture file.
	Packets uint64 `protobuf:"varint,2,opt,name=packets,proto3" json:"packets,omitempty"`
	// bytes is the size of the capture file in bytes.
	Bytes uint64 `protobuf:"varint,3,opt,name=bytes,proto3" json:"bytes,omitempty"`
	// dropped is the number of sessions that the capture missed, not packets.
	// It is the sum of dropped_overflow, dropped_oversize, cut_at_stop,
	// dropped_memory, and dropped_evicted. An agent of version 0.2.3 or earlier
	// counts its causes and does not send the fields. An agent of version 0.2.12
	// or earlier has neither dropped_memory nor dropped_evicted.
	Dropped uint64 `protobuf:"varint,4,opt,name=dropped,proto3" json:"dropped,omitempty"`
	// digest is sha256:<64 lowercase hex> over the bytes of the capture file,
	// which is in the pcapng format.
	Digest string `protobuf:"bytes,5,opt,name=digest,proto3" json:"digest,omitempty"`
	// dropped_overflow is the number of sessions that ended while the writer
	// queue of the capture was full, so the capture did not record them. Absent
	// when the agent is of version 0.2.3 or earlier.
	DroppedOverflow *uint64 `protobuf:"varint,6,opt,name=dropped_overflow,json=droppedOverflow,proto3,oneof" json:"dropped_overflow,omitempty"`
	// dropped_oversize is the number of sessions that the capture did not
	// record because they could not fit into one ring file of the capture.
	// Absent when the agent is of version 0.2.3 or earlier.
	DroppedOversize *uint64 `protobuf:"varint,7,opt,name=dropped_oversize,json=droppedOversize,proto3,oneof" json:"dropped_oversize,omitempty"`
	// cut_at_stop is the number of sessions that were still open when the
	// capture stopped, or that finished after its writer had ended, so the
	// capture did not record them. A capture that stops at rest reports 0.
	// Absent when the agent is of version 0.2.3 or earlier.
	CutAtStop *uint64 `protobuf:"varint,8,opt,name=cut_at_stop,json=cutAtStop,proto3,oneof" json:"cut_at_stop,omitempty"`
	// sessions_truncated is the number of sessions in the file that carried more
	// payload bytes than session_limit_bytes. The file holds the first
	// session_limit_bytes of each, both directions together, and the first frame
	// of each has a packet comment that says so. It is no part of dropped, which
	// counts sessions that are not in the file. Sessions that the port filter
	// left out, or that the ring evicted, do not count. Absent when the agent is
	// of version 0.2.11 or earlier.
	SessionsTruncated *uint64 `protobuf:"varint,9,opt,name=sessions_truncated,json=sessionsTruncated,proto3,oneof" json:"sessions_truncated,omitempty"`
	// bytes_truncated is the number of payload bytes, of both directions, that
	// the truncated sessions of the file carried and the file lacks. It is no
	// part of dropped. Absent when the agent is of version 0.2.11 or earlier.
	BytesTruncated *uint64 `protobuf:"varint,10,opt,name=bytes_truncated,json=bytesTruncated,proto3,oneof" json:"bytes_truncated,omitempty"`
	// session_limit_bytes is the most payload bytes that the capture records of
	// one session. Absent when the agent is of version 0.2.11 or earlier.
	SessionLimitBytes *uint64 `protobuf:"varint,11,opt,name=session_limit_bytes,json=sessionLimitBytes,proto3,oneof" json:"session_limit_bytes,omitempty"`
	// ended_by says what ended the capture, the first of its causes. Absent
	// when the agent is of version 0.2.12 or earlier.
	EndedBy *CaptureEndCause `protobuf:"varint,12,opt,name=ended_by,json=endedBy,proto3,enum=fps.agent.v1.CaptureEndCause,oneof" json:"ended_by,omitempty"`
	// dropped_memory is the number of sessions that the capture did not record
	// because its memory budget was full. Absent when the agent is of version
	// 0.2.12 or earlier.
	DroppedMemory *uint64 `protobuf:"varint,13,opt,name=dropped_memory,json=droppedMemory,proto3,oneof" json:"dropped_memory,omitempty"`
	// dropped_evicted is the number of sessions that the capture wrote and
	// then removed with the oldest ring file, to keep the file within its
	// bound. Absent when the agent is of version 0.2.12 or earlier.
	DroppedEvicted *uint64 `protobuf:"varint,14,opt,name=dropped_evicted,json=droppedEvicted,proto3,oneof" json:"dropped_evicted,omitempty"`
	unknownFields  protoimpl.UnknownFields
	sizeCache      protoimpl.SizeCache
}

func (x *StopCaptureResult) Reset() {
	*x = StopCaptureResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[29]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StopCaptureResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StopCaptureResult) ProtoMessage() {}

func (x *StopCaptureResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[29]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StopCaptureResult.ProtoReflect.Descriptor instead.
func (*StopCaptureResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{29}
}

func (x *StopCaptureResult) GetCaptureId() string {
	if x != nil {
		return x.CaptureId
	}
	return ""
}

func (x *StopCaptureResult) GetPackets() uint64 {
	if x != nil {
		return x.Packets
	}
	return 0
}

func (x *StopCaptureResult) GetBytes() uint64 {
	if x != nil {
		return x.Bytes
	}
	return 0
}

func (x *StopCaptureResult) GetDropped() uint64 {
	if x != nil {
		return x.Dropped
	}
	return 0
}

func (x *StopCaptureResult) GetDigest() string {
	if x != nil {
		return x.Digest
	}
	return ""
}

func (x *StopCaptureResult) GetDroppedOverflow() uint64 {
	if x != nil && x.DroppedOverflow != nil {
		return *x.DroppedOverflow
	}
	return 0
}

func (x *StopCaptureResult) GetDroppedOversize() uint64 {
	if x != nil && x.DroppedOversize != nil {
		return *x.DroppedOversize
	}
	return 0
}

func (x *StopCaptureResult) GetCutAtStop() uint64 {
	if x != nil && x.CutAtStop != nil {
		return *x.CutAtStop
	}
	return 0
}

func (x *StopCaptureResult) GetSessionsTruncated() uint64 {
	if x != nil && x.SessionsTruncated != nil {
		return *x.SessionsTruncated
	}
	return 0
}

func (x *StopCaptureResult) GetBytesTruncated() uint64 {
	if x != nil && x.BytesTruncated != nil {
		return *x.BytesTruncated
	}
	return 0
}

func (x *StopCaptureResult) GetSessionLimitBytes() uint64 {
	if x != nil && x.SessionLimitBytes != nil {
		return *x.SessionLimitBytes
	}
	return 0
}

func (x *StopCaptureResult) GetEndedBy() CaptureEndCause {
	if x != nil && x.EndedBy != nil {
		return *x.EndedBy
	}
	return CaptureEndCause_CAPTURE_END_CAUSE_UNSPECIFIED
}

func (x *StopCaptureResult) GetDroppedMemory() uint64 {
	if x != nil && x.DroppedMemory != nil {
		return *x.DroppedMemory
	}
	return 0
}

func (x *StopCaptureResult) GetDroppedEvicted() uint64 {
	if x != nil && x.DroppedEvicted != nil {
		return *x.DroppedEvicted
	}
	return 0
}

// CommandError reports why a command failed.
type CommandError struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// code classifies the failure.
	Code ErrorCode `protobuf:"varint,1,opt,name=code,proto3,enum=fps.agent.v1.ErrorCode" json:"code,omitempty"`
	// message explains the failure in one sentence.
	Message       string `protobuf:"bytes,2,opt,name=message,proto3" json:"message,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *CommandError) Reset() {
	*x = CommandError{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[30]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *CommandError) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*CommandError) ProtoMessage() {}

func (x *CommandError) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[30]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use CommandError.ProtoReflect.Descriptor instead.
func (*CommandError) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{30}
}

func (x *CommandError) GetCode() ErrorCode {
	if x != nil {
		return x.Code
	}
	return ErrorCode_ERROR_CODE_UNSPECIFIED
}

func (x *CommandError) GetMessage() string {
	if x != nil {
		return x.Message
	}
	return ""
}

// PrepareResult confirms that the plan is loaded.
type PrepareResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id echoes the plan identifier.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// state is AGENT_STATE_PREPARED.
	State         AgentState `protobuf:"varint,2,opt,name=state,proto3,enum=fps.agent.v1.AgentState" json:"state,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *PrepareResult) Reset() {
	*x = PrepareResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[31]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *PrepareResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*PrepareResult) ProtoMessage() {}

func (x *PrepareResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[31]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use PrepareResult.ProtoReflect.Descriptor instead.
func (*PrepareResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{31}
}

func (x *PrepareResult) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *PrepareResult) GetState() AgentState {
	if x != nil {
		return x.State
	}
	return AgentState_AGENT_STATE_UNSPECIFIED
}

// StartResult confirms the start.
type StartResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// started_at is the agent clock time at which the first phase began or
	// will begin.
	StartedAt     *timestamppb.Timestamp `protobuf:"bytes,1,opt,name=started_at,json=startedAt,proto3" json:"started_at,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *StartResult) Reset() {
	*x = StartResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[32]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StartResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StartResult) ProtoMessage() {}

func (x *StartResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[32]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StartResult.ProtoReflect.Descriptor instead.
func (*StartResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{32}
}

func (x *StartResult) GetStartedAt() *timestamppb.Timestamp {
	if x != nil {
		return x.StartedAt
	}
	return nil
}

// StopResult reports the end of the run.
type StopResult struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// state is the agent state after the command, normally AGENT_STATE_STOPPED,
	// or AGENT_STATE_IDLE for a plan that never started.
	State AgentState `protobuf:"varint,1,opt,name=state,proto3,enum=fps.agent.v1.AgentState" json:"state,omitempty"`
	// final_snapshot is the last counter snapshot of the run, when the run started.
	FinalSnapshot *CounterSnapshot `protobuf:"bytes,2,opt,name=final_snapshot,json=finalSnapshot,proto3" json:"final_snapshot,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *StopResult) Reset() {
	*x = StopResult{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[33]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *StopResult) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*StopResult) ProtoMessage() {}

func (x *StopResult) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[33]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use StopResult.ProtoReflect.Descriptor instead.
func (*StopResult) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{33}
}

func (x *StopResult) GetState() AgentState {
	if x != nil {
		return x.State
	}
	return AgentState_AGENT_STATE_UNSPECIFIED
}

func (x *StopResult) GetFinalSnapshot() *CounterSnapshot {
	if x != nil {
		return x.FinalSnapshot
	}
	return nil
}

// CounterSnapshot holds the counters of one agent, or of one worker when
// PrepareCommand.per_worker is set. The agent sends one per counter interval
// from Start until the final snapshot. Counters and histograms are cumulative
// from the start of the run, so a lost snapshot loses no data.
type CounterSnapshot struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id names the plan.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// sequence increases by one for every snapshot of the run, starting at 1.
	// It continues across sessions, so the controller can drop duplicates
	// after a reconnection.
	Sequence uint64 `protobuf:"varint,2,opt,name=sequence,proto3" json:"sequence,omitempty"`
	// time is the agent clock time of the snapshot.
	Time *timestamppb.Timestamp `protobuf:"bytes,3,opt,name=time,proto3" json:"time,omitempty"`
	// phase is the name of the load phase at the time of the snapshot.
	Phase string `protobuf:"bytes,4,opt,name=phase,proto3" json:"phase,omitempty"`
	// worker_id names the worker for a per worker snapshot.
	WorkerId uint32 `protobuf:"varint,5,opt,name=worker_id,json=workerId,proto3" json:"worker_id,omitempty"`
	// aggregate is true when the snapshot sums all workers.
	Aggregate bool `protobuf:"varint,6,opt,name=aggregate,proto3" json:"aggregate,omitempty"`
	// is_final is true for the last snapshot of the run.
	IsFinal bool `protobuf:"varint,7,opt,name=is_final,json=isFinal,proto3" json:"is_final,omitempty"`
	// counters holds counter and gauge values.
	Counters []*CounterValue `protobuf:"bytes,8,rep,name=counters,proto3" json:"counters,omitempty"`
	// histograms holds latency and size distributions.
	Histograms    []*HistogramValue `protobuf:"bytes,9,rep,name=histograms,proto3" json:"histograms,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *CounterSnapshot) Reset() {
	*x = CounterSnapshot{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[34]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *CounterSnapshot) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*CounterSnapshot) ProtoMessage() {}

func (x *CounterSnapshot) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[34]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use CounterSnapshot.ProtoReflect.Descriptor instead.
func (*CounterSnapshot) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{34}
}

func (x *CounterSnapshot) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *CounterSnapshot) GetSequence() uint64 {
	if x != nil {
		return x.Sequence
	}
	return 0
}

func (x *CounterSnapshot) GetTime() *timestamppb.Timestamp {
	if x != nil {
		return x.Time
	}
	return nil
}

func (x *CounterSnapshot) GetPhase() string {
	if x != nil {
		return x.Phase
	}
	return ""
}

func (x *CounterSnapshot) GetWorkerId() uint32 {
	if x != nil {
		return x.WorkerId
	}
	return 0
}

func (x *CounterSnapshot) GetAggregate() bool {
	if x != nil {
		return x.Aggregate
	}
	return false
}

func (x *CounterSnapshot) GetIsFinal() bool {
	if x != nil {
		return x.IsFinal
	}
	return false
}

func (x *CounterSnapshot) GetCounters() []*CounterValue {
	if x != nil {
		return x.Counters
	}
	return nil
}

func (x *CounterSnapshot) GetHistograms() []*HistogramValue {
	if x != nil {
		return x.Histograms
	}
	return nil
}

// CounterValue is one counter or gauge.
type CounterValue struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// metric is a metric name from contracts/metrics/catalog.yaml, such as
	// sessions.attempted. The catalog defines the unit, the level, the kind,
	// and the allowed labels.
	Metric string `protobuf:"bytes,1,opt,name=metric,proto3" json:"metric,omitempty"`
	// labels qualify the value, such as scenario or port, as the catalog allows.
	Labels map[string]string `protobuf:"bytes,2,rep,name=labels,proto3" json:"labels,omitempty" protobuf_key:"bytes,1,opt,name=key" protobuf_val:"bytes,2,opt,name=value"`
	// value holds a counter or a gauge, as the catalog kind requires.
	//
	// Types that are valid to be assigned to Value:
	//
	//	*CounterValue_Count
	//	*CounterValue_Gauge
	Value         isCounterValue_Value `protobuf_oneof:"value"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *CounterValue) Reset() {
	*x = CounterValue{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[35]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *CounterValue) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*CounterValue) ProtoMessage() {}

func (x *CounterValue) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[35]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use CounterValue.ProtoReflect.Descriptor instead.
func (*CounterValue) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{35}
}

func (x *CounterValue) GetMetric() string {
	if x != nil {
		return x.Metric
	}
	return ""
}

func (x *CounterValue) GetLabels() map[string]string {
	if x != nil {
		return x.Labels
	}
	return nil
}

func (x *CounterValue) GetValue() isCounterValue_Value {
	if x != nil {
		return x.Value
	}
	return nil
}

func (x *CounterValue) GetCount() uint64 {
	if x != nil {
		if x, ok := x.Value.(*CounterValue_Count); ok {
			return x.Count
		}
	}
	return 0
}

func (x *CounterValue) GetGauge() float64 {
	if x != nil {
		if x, ok := x.Value.(*CounterValue_Gauge); ok {
			return x.Gauge
		}
	}
	return 0
}

type isCounterValue_Value interface {
	isCounterValue_Value()
}

type CounterValue_Count struct {
	// count is a monotonic counter value.
	Count uint64 `protobuf:"varint,3,opt,name=count,proto3,oneof"`
}

type CounterValue_Gauge struct {
	// gauge is an instantaneous value.
	Gauge float64 `protobuf:"fixed64,4,opt,name=gauge,proto3,oneof"`
}

func (*CounterValue_Count) isCounterValue_Value() {}

func (*CounterValue_Gauge) isCounterValue_Value() {}

// HistogramValue is one cumulative distribution.
type HistogramValue struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// metric is a histogram name from contracts/metrics/catalog.yaml.
	Metric string `protobuf:"bytes,1,opt,name=metric,proto3" json:"metric,omitempty"`
	// labels qualify the value, as the catalog allows.
	Labels map[string]string `protobuf:"bytes,2,rep,name=labels,proto3" json:"labels,omitempty" protobuf_key:"bytes,1,opt,name=key" protobuf_val:"bytes,2,opt,name=value"`
	// count is the number of recorded values.
	Count uint64 `protobuf:"varint,3,opt,name=count,proto3" json:"count,omitempty"`
	// hdr_v2 is the histogram in the compressed HdrHistogram V2 encoding, in
	// the unit that the catalog names.
	HdrV2         []byte `protobuf:"bytes,4,opt,name=hdr_v2,json=hdrV2,proto3" json:"hdr_v2,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *HistogramValue) Reset() {
	*x = HistogramValue{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[36]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *HistogramValue) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*HistogramValue) ProtoMessage() {}

func (x *HistogramValue) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[36]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use HistogramValue.ProtoReflect.Descriptor instead.
func (*HistogramValue) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{36}
}

func (x *HistogramValue) GetMetric() string {
	if x != nil {
		return x.Metric
	}
	return ""
}

func (x *HistogramValue) GetLabels() map[string]string {
	if x != nil {
		return x.Labels
	}
	return nil
}

func (x *HistogramValue) GetCount() uint64 {
	if x != nil {
		return x.Count
	}
	return 0
}

func (x *HistogramValue) GetHdrV2() []byte {
	if x != nil {
		return x.HdrV2
	}
	return nil
}

// Plan is the compiled share of one test for one agent. The controller
// produces it, and the standalone agent mode reads it from a JSON file in the
// proto3 JSON mapping.
type Plan struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// plan_id is unique per run and agent, by convention <run_id>/<agent_id>.
	PlanId string `protobuf:"bytes,1,opt,name=plan_id,json=planId,proto3" json:"plan_id,omitempty"`
	// run_id names the run.
	RunId string `protobuf:"bytes,2,opt,name=run_id,json=runId,proto3" json:"run_id,omitempty"`
	// agent_id names the agent that executes the plan.
	AgentId string `protobuf:"bytes,3,opt,name=agent_id,json=agentId,proto3" json:"agent_id,omitempty"`
	// test_name copies metadata.name of the test configuration.
	TestName string `protobuf:"bytes,4,opt,name=test_name,json=testName,proto3" json:"test_name,omitempty"`
	// engine_api is the contract version that the plan targets, such as 0.1.0.
	EngineApi string `protobuf:"bytes,5,opt,name=engine_api,json=engineApi,proto3" json:"engine_api,omitempty"`
	// seed is the run seed, and it is equal in every plan of a run. Each worker
	// derives its generators from the seed, agent_index, the worker id, and the
	// session id, so a replay with the same seed and the same agents reproduces
	// every session. What both sides of a run must agree on, which is the
	// authority of its TLS certificates, derives from the seed alone.
	Seed uint64 `protobuf:"varint,6,opt,name=seed,proto3" json:"seed,omitempty"`
	// topology copies the topology of the test configuration.
	Topology Topology `protobuf:"varint,7,opt,name=topology,proto3,enum=fps.agent.v1.Topology" json:"topology,omitempty"`
	// backend selects the transport backend for every port.
	Backend Backend `protobuf:"varint,8,opt,name=backend,proto3,enum=fps.agent.v1.Backend" json:"backend,omitempty"`
	// modules lists every module that the plan needs, with its digest.
	Modules []*ModuleRef `protobuf:"bytes,9,rep,name=modules,proto3" json:"modules,omitempty"`
	// scenarios carries the source of every scenario that the mix uses.
	Scenarios []*ScenarioSource `protobuf:"bytes,10,rep,name=scenarios,proto3" json:"scenarios,omitempty"`
	// mix lists the resolved mix entries with their effective parameters.
	Mix []*MixEntry `protobuf:"bytes,11,rep,name=mix,proto3" json:"mix,omitempty"`
	// ports lists the traffic ports of this agent.
	Ports []*PortBinding `protobuf:"bytes,12,rep,name=ports,proto3" json:"ports,omitempty"`
	// host_pools lists the slice of each host pool that this agent emulates.
	HostPools []*HostPoolSlice `protobuf:"bytes,13,rep,name=host_pools,json=hostPools,proto3" json:"host_pools,omitempty"`
	// external_servers lists real servers for TOPOLOGY_CLIENT_SIM.
	ExternalServers []*ExternalServer `protobuf:"bytes,14,rep,name=external_servers,json=externalServers,proto3" json:"external_servers,omitempty"`
	// workers lists one entry per worker, each pinned to one core.
	Workers []*WorkerPlan `protobuf:"bytes,15,rep,name=workers,proto3" json:"workers,omitempty"`
	// load holds the objective and the load phases.
	Load *LoadPlan `protobuf:"bytes,16,opt,name=load,proto3" json:"load,omitempty"`
	// warmup is the time from the start that statistics exclude.
	Warmup *durationpb.Duration `protobuf:"bytes,17,opt,name=warmup,proto3" json:"warmup,omitempty"`
	// criteria are pass and fail rules. Only the standalone agent mode
	// evaluates them. The controller evaluates criteria over all agents.
	Criteria []*Criterion `protobuf:"bytes,18,rep,name=criteria,proto3" json:"criteria,omitempty"`
	// agent_index is the place of the agent among the agents of the run,
	// ordered by the UTF-8 bytes of their agent ids and counted from 0. The
	// controller sets it, and no two plans of a run carry the same index. The
	// agent mixes it into the seed of its generators, so the agents of a run
	// draw different streams. Zero leaves the seed as it is, so a run on one
	// agent and a plan file without the field keep their streams. Added in
	// 0.2.8.
	AgentIndex uint32 `protobuf:"varint,19,opt,name=agent_index,json=agentIndex,proto3" json:"agent_index,omitempty"`
	// drain_timeout is how long the client sessions that are still open when
	// the load phases end may take to finish. The agent resets the sessions
	// that are open after it, and they count as failed with the reason aborted.
	// An agent that only serves keeps its servers at least 5 s longer than this.
	// Absent means 30 s. Zero resets the open sessions when the load phases end.
	// It does not bound a StopCommand, which carries its own drain_timeout.
	// Added in 0.2.11.
	DrainTimeout  *durationpb.Duration `protobuf:"bytes,20,opt,name=drain_timeout,json=drainTimeout,proto3" json:"drain_timeout,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *Plan) Reset() {
	*x = Plan{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[37]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *Plan) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*Plan) ProtoMessage() {}

func (x *Plan) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[37]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use Plan.ProtoReflect.Descriptor instead.
func (*Plan) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{37}
}

func (x *Plan) GetPlanId() string {
	if x != nil {
		return x.PlanId
	}
	return ""
}

func (x *Plan) GetRunId() string {
	if x != nil {
		return x.RunId
	}
	return ""
}

func (x *Plan) GetAgentId() string {
	if x != nil {
		return x.AgentId
	}
	return ""
}

func (x *Plan) GetTestName() string {
	if x != nil {
		return x.TestName
	}
	return ""
}

func (x *Plan) GetEngineApi() string {
	if x != nil {
		return x.EngineApi
	}
	return ""
}

func (x *Plan) GetSeed() uint64 {
	if x != nil {
		return x.Seed
	}
	return 0
}

func (x *Plan) GetTopology() Topology {
	if x != nil {
		return x.Topology
	}
	return Topology_TOPOLOGY_UNSPECIFIED
}

func (x *Plan) GetBackend() Backend {
	if x != nil {
		return x.Backend
	}
	return Backend_BACKEND_UNSPECIFIED
}

func (x *Plan) GetModules() []*ModuleRef {
	if x != nil {
		return x.Modules
	}
	return nil
}

func (x *Plan) GetScenarios() []*ScenarioSource {
	if x != nil {
		return x.Scenarios
	}
	return nil
}

func (x *Plan) GetMix() []*MixEntry {
	if x != nil {
		return x.Mix
	}
	return nil
}

func (x *Plan) GetPorts() []*PortBinding {
	if x != nil {
		return x.Ports
	}
	return nil
}

func (x *Plan) GetHostPools() []*HostPoolSlice {
	if x != nil {
		return x.HostPools
	}
	return nil
}

func (x *Plan) GetExternalServers() []*ExternalServer {
	if x != nil {
		return x.ExternalServers
	}
	return nil
}

func (x *Plan) GetWorkers() []*WorkerPlan {
	if x != nil {
		return x.Workers
	}
	return nil
}

func (x *Plan) GetLoad() *LoadPlan {
	if x != nil {
		return x.Load
	}
	return nil
}

func (x *Plan) GetWarmup() *durationpb.Duration {
	if x != nil {
		return x.Warmup
	}
	return nil
}

func (x *Plan) GetCriteria() []*Criterion {
	if x != nil {
		return x.Criteria
	}
	return nil
}

func (x *Plan) GetAgentIndex() uint32 {
	if x != nil {
		return x.AgentIndex
	}
	return 0
}

func (x *Plan) GetDrainTimeout() *durationpb.Duration {
	if x != nil {
		return x.DrainTimeout
	}
	return nil
}

// ModuleRef pins one module by name, version, and digest.
type ModuleRef struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the module name from its manifest.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// version is the module version from its manifest.
	Version string `protobuf:"bytes,2,opt,name=version,proto3" json:"version,omitempty"`
	// digest is sha256:<64 lowercase hex> over the module tree as
	// contracts/README.md defines it. The agent refuses a module whose digest
	// differs.
	Digest string `protobuf:"bytes,3,opt,name=digest,proto3" json:"digest,omitempty"`
	// signature is the Ed25519 signature, 64 bytes, over the UTF-8 bytes of the
	// digest field. It is empty for a module without a signature. The agent
	// verifies it against the registry key that signature_key_id names, and
	// refuses an unsigned or wrongly signed module outside developer mode.
	// The signature is not part of the module tree, so it does not change the
	// digest.
	Signature []byte `protobuf:"bytes,4,opt,name=signature,proto3" json:"signature,omitempty"`
	// signature_key_id names the registry key that made the signature, and is
	// empty when signature is empty.
	SignatureKeyId string `protobuf:"bytes,5,opt,name=signature_key_id,json=signatureKeyId,proto3" json:"signature_key_id,omitempty"`
	// settings holds the module settings of the test for this module, a JSON
	// object that conforms to the settings schema of the module manifest. The
	// controller copies modules.<name>.settings of the test configuration here.
	// The settings are not part of the module tree, so they do not change the
	// digest. The field is unset when the test gives the module no settings.
	Settings      *structpb.Struct `protobuf:"bytes,6,opt,name=settings,proto3" json:"settings,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *ModuleRef) Reset() {
	*x = ModuleRef{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[38]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *ModuleRef) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*ModuleRef) ProtoMessage() {}

func (x *ModuleRef) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[38]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use ModuleRef.ProtoReflect.Descriptor instead.
func (*ModuleRef) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{38}
}

func (x *ModuleRef) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *ModuleRef) GetVersion() string {
	if x != nil {
		return x.Version
	}
	return ""
}

func (x *ModuleRef) GetDigest() string {
	if x != nil {
		return x.Digest
	}
	return ""
}

func (x *ModuleRef) GetSignature() []byte {
	if x != nil {
		return x.Signature
	}
	return nil
}

func (x *ModuleRef) GetSignatureKeyId() string {
	if x != nil {
		return x.SignatureKeyId
	}
	return ""
}

func (x *ModuleRef) GetSettings() *structpb.Struct {
	if x != nil {
		return x.Settings
	}
	return nil
}

// ScenarioSource carries one scenario file.
type ScenarioSource struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// ref is <module>/<scenario>, as in the profile mix of the test configuration.
	Ref string `protobuf:"bytes,1,opt,name=ref,proto3" json:"ref,omitempty"`
	// module is the module that exports the scenario.
	Module string `protobuf:"bytes,2,opt,name=module,proto3" json:"module,omitempty"`
	// source is the scenario file in YAML, conforming to
	// contracts/schemas/scenario.schema.json.
	Source string `protobuf:"bytes,3,opt,name=source,proto3" json:"source,omitempty"`
	// digest is sha256:<64 lowercase hex> over the UTF-8 bytes of source.
	Digest        string `protobuf:"bytes,4,opt,name=digest,proto3" json:"digest,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *ScenarioSource) Reset() {
	*x = ScenarioSource{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[39]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *ScenarioSource) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*ScenarioSource) ProtoMessage() {}

func (x *ScenarioSource) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[39]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use ScenarioSource.ProtoReflect.Descriptor instead.
func (*ScenarioSource) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{39}
}

func (x *ScenarioSource) GetRef() string {
	if x != nil {
		return x.Ref
	}
	return ""
}

func (x *ScenarioSource) GetModule() string {
	if x != nil {
		return x.Module
	}
	return ""
}

func (x *ScenarioSource) GetSource() string {
	if x != nil {
		return x.Source
	}
	return ""
}

func (x *ScenarioSource) GetDigest() string {
	if x != nil {
		return x.Digest
	}
	return ""
}

// MixEntry is one resolved entry of the profile mix.
type MixEntry struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// id names the entry within the plan. Worker rates refer to it.
	Id string `protobuf:"bytes,1,opt,name=id,proto3" json:"id,omitempty"`
	// scenario is the ref of a ScenarioSource in the same plan.
	Scenario string `protobuf:"bytes,2,opt,name=scenario,proto3" json:"scenario,omitempty"`
	// weight is the session share of the entry, between 0 and 1. The shares of
	// a plan sum to 1. For the bytes basis the compiler has already converted
	// the byte weights into session shares, and the agent uses the field as it is.
	Weight float64 `protobuf:"fixed64,3,opt,name=weight,proto3" json:"weight,omitempty"`
	// params holds the effective scenario variables after test overrides.
	Params *structpb.Struct `protobuf:"bytes,4,opt,name=params,proto3" json:"params,omitempty"`
	// client_pool names the client host pool, or is empty for the default.
	ClientPool string `protobuf:"bytes,5,opt,name=client_pool,json=clientPool,proto3" json:"client_pool,omitempty"`
	// server_pool names the server host pool, or is empty for the default.
	ServerPool    string `protobuf:"bytes,6,opt,name=server_pool,json=serverPool,proto3" json:"server_pool,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *MixEntry) Reset() {
	*x = MixEntry{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[40]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *MixEntry) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*MixEntry) ProtoMessage() {}

func (x *MixEntry) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[40]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use MixEntry.ProtoReflect.Descriptor instead.
func (*MixEntry) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{40}
}

func (x *MixEntry) GetId() string {
	if x != nil {
		return x.Id
	}
	return ""
}

func (x *MixEntry) GetScenario() string {
	if x != nil {
		return x.Scenario
	}
	return ""
}

func (x *MixEntry) GetWeight() float64 {
	if x != nil {
		return x.Weight
	}
	return 0
}

func (x *MixEntry) GetParams() *structpb.Struct {
	if x != nil {
		return x.Params
	}
	return nil
}

func (x *MixEntry) GetClientPool() string {
	if x != nil {
		return x.ClientPool
	}
	return ""
}

func (x *MixEntry) GetServerPool() string {
	if x != nil {
		return x.ServerPool
	}
	return ""
}

// PortBinding maps a test port to a local interface.
type PortBinding struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the port name from the test configuration.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// interface_name is the local interface, the part of the location after the slash.
	InterfaceName string `protobuf:"bytes,2,opt,name=interface_name,json=interfaceName,proto3" json:"interface_name,omitempty"`
	// mtu is the MTU to configure, or zero to keep the current value.
	Mtu           uint32 `protobuf:"varint,3,opt,name=mtu,proto3" json:"mtu,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *PortBinding) Reset() {
	*x = PortBinding{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[41]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *PortBinding) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*PortBinding) ProtoMessage() {}

func (x *PortBinding) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[41]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use PortBinding.ProtoReflect.Descriptor instead.
func (*PortBinding) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{41}
}

func (x *PortBinding) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *PortBinding) GetInterfaceName() string {
	if x != nil {
		return x.InterfaceName
	}
	return ""
}

func (x *PortBinding) GetMtu() uint32 {
	if x != nil {
		return x.Mtu
	}
	return 0
}

// HostPoolSlice is the part of one host pool that this agent emulates. Host
// index i of a pool maps to the i-th address of its prefix, counting from the
// first address after the network address and skipping the gateway, and for
// IPv4 also skipping the broadcast address. A slice with dhcp4 has no prefix,
// and its hosts take their addresses from their leases.
//
// A slice of count 0 names a pool that other agents run: a server slice the
// servers that the clients of this plan dial (0.2.9), and a client slice the
// clients that dial its servers (0.2.10). See HostPoolSlice.count.
type HostPoolSlice struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the host pool name from the test configuration.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// port is the port name that the pool sits on.
	Port string `protobuf:"bytes,2,opt,name=port,proto3" json:"port,omitempty"`
	// role is the role of the pool.
	Role HostRole `protobuf:"varint,3,opt,name=role,proto3,enum=fps.agent.v1.HostRole" json:"role,omitempty"`
	// ipv4_prefix is the IPv4 prefix of the whole pool, such as 10.10.0.0/16.
	Ipv4Prefix string `protobuf:"bytes,4,opt,name=ipv4_prefix,json=ipv4Prefix,proto3" json:"ipv4_prefix,omitempty"`
	// ipv6_prefix is the IPv6 prefix of the whole pool.
	Ipv6Prefix string `protobuf:"bytes,5,opt,name=ipv6_prefix,json=ipv6Prefix,proto3" json:"ipv6_prefix,omitempty"`
	// pool_count is the number of hosts in the whole pool across all agents.
	PoolCount uint32 `protobuf:"varint,6,opt,name=pool_count,json=poolCount,proto3" json:"pool_count,omitempty"`
	// offset is the pool index of the first host of this slice.
	Offset uint32 `protobuf:"varint,7,opt,name=offset,proto3" json:"offset,omitempty"`
	// count is the number of hosts in this slice. It is at least 1, except in
	// two cases. A server slice of count 0 (0.2.9) means that the hosts of this
	// pool run on other agents, and that the clients of this plan dial the
	// indices 0 to pool_count - 1. offset is then 0, pool_count is greater
	// than 0, and no worker of the plan has a host range in this pool. port
	// names a port of this plan, the one through which its clients reach the
	// hosts. Readers have these duties. The controller sends such a slice only
	// to an agent whose Capabilities.engine_api is 0.2.10 or later, so an agent
	// below 0.2.10 never receives it. An agent dials the whole pool and starts
	// no server for the slice. The AF_XDP backend needs both sides of a session
	// in one process, so it refuses a plan with such a slice.
	//
	// A client slice of count 0 (0.2.10) means that the hosts of this pool run
	// on other agents and dial servers of this plan. offset is then 0,
	// pool_count is greater than 0, no worker of the plan has a host range in
	// this pool, and it has no dhcp4. port names the port of this plan through
	// which the servers reach the hosts. The slice gives the agent no address
	// and no session, and no mix entry names it: the entry of those clients
	// keeps an empty client_pool, which never reads as such a slice. The agent
	// checks before a run that its answers to the hosts leave through port.
	Count uint32 `protobuf:"varint,8,opt,name=count,proto3" json:"count,omitempty"`
	// gateway is the gateway address, or is empty.
	Gateway string `protobuf:"bytes,9,opt,name=gateway,proto3" json:"gateway,omitempty"`
	// vlan is the VLAN id, or zero for untagged.
	Vlan uint32 `protobuf:"varint,10,opt,name=vlan,proto3" json:"vlan,omitempty"`
	// mac_base is the MAC address of pool index 0. Host index i uses
	// mac_base plus i, so addresses stay unique across agents.
	MacBase string `protobuf:"bytes,11,opt,name=mac_base,json=macBase,proto3" json:"mac_base,omitempty"`
	// os_profile names the host OS profile.
	OsProfile string `protobuf:"bytes,12,opt,name=os_profile,json=osProfile,proto3" json:"os_profile,omitempty"`
	// dhcp4 is set when the hosts of this slice obtain their IPv4 addresses
	// and their router through DHCP. Presence means DHCP, and ipv4_prefix,
	// ipv6_prefix, and gateway are then all empty. Host index i keeps the MAC
	// address mac_base plus i and takes its address from its lease. Only a
	// client slice may set it. An agent that cannot lease fails Prepare with
	// an error that names dhcp4. Added in 0.2.6.
	Dhcp4         *Dhcp4 `protobuf:"bytes,13,opt,name=dhcp4,proto3" json:"dhcp4,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *HostPoolSlice) Reset() {
	*x = HostPoolSlice{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[42]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *HostPoolSlice) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*HostPoolSlice) ProtoMessage() {}

func (x *HostPoolSlice) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[42]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use HostPoolSlice.ProtoReflect.Descriptor instead.
func (*HostPoolSlice) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{42}
}

func (x *HostPoolSlice) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *HostPoolSlice) GetPort() string {
	if x != nil {
		return x.Port
	}
	return ""
}

func (x *HostPoolSlice) GetRole() HostRole {
	if x != nil {
		return x.Role
	}
	return HostRole_HOST_ROLE_UNSPECIFIED
}

func (x *HostPoolSlice) GetIpv4Prefix() string {
	if x != nil {
		return x.Ipv4Prefix
	}
	return ""
}

func (x *HostPoolSlice) GetIpv6Prefix() string {
	if x != nil {
		return x.Ipv6Prefix
	}
	return ""
}

func (x *HostPoolSlice) GetPoolCount() uint32 {
	if x != nil {
		return x.PoolCount
	}
	return 0
}

func (x *HostPoolSlice) GetOffset() uint32 {
	if x != nil {
		return x.Offset
	}
	return 0
}

func (x *HostPoolSlice) GetCount() uint32 {
	if x != nil {
		return x.Count
	}
	return 0
}

func (x *HostPoolSlice) GetGateway() string {
	if x != nil {
		return x.Gateway
	}
	return ""
}

func (x *HostPoolSlice) GetVlan() uint32 {
	if x != nil {
		return x.Vlan
	}
	return 0
}

func (x *HostPoolSlice) GetMacBase() string {
	if x != nil {
		return x.MacBase
	}
	return ""
}

func (x *HostPoolSlice) GetOsProfile() string {
	if x != nil {
		return x.OsProfile
	}
	return ""
}

func (x *HostPoolSlice) GetDhcp4() *Dhcp4 {
	if x != nil {
		return x.Dhcp4
	}
	return nil
}

// Dhcp4 marks a host pool slice that uses DHCP for IPv4. It has no field yet,
// and later options will be added as optional fields. Added in 0.2.6.
type Dhcp4 struct {
	state         protoimpl.MessageState `protogen:"open.v1"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *Dhcp4) Reset() {
	*x = Dhcp4{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[43]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *Dhcp4) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*Dhcp4) ProtoMessage() {}

func (x *Dhcp4) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[43]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use Dhcp4.ProtoReflect.Descriptor instead.
func (*Dhcp4) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{43}
}

// ExternalServer is a real server for TOPOLOGY_CLIENT_SIM.
type ExternalServer struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the server name from the test configuration.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// address is a host name or an IP address.
	Address string `protobuf:"bytes,2,opt,name=address,proto3" json:"address,omitempty"`
	// port is the server port, or zero for the scenario default.
	Port          uint32 `protobuf:"varint,3,opt,name=port,proto3" json:"port,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *ExternalServer) Reset() {
	*x = ExternalServer{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[44]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *ExternalServer) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*ExternalServer) ProtoMessage() {}

func (x *ExternalServer) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[44]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use ExternalServer.ProtoReflect.Descriptor instead.
func (*ExternalServer) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{44}
}

func (x *ExternalServer) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *ExternalServer) GetAddress() string {
	if x != nil {
		return x.Address
	}
	return ""
}

func (x *ExternalServer) GetPort() uint32 {
	if x != nil {
		return x.Port
	}
	return 0
}

// WorkerPlan is the share of one worker. A worker owns its hosts and
// sessions, and every session stays on its worker.
type WorkerPlan struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// worker_id is unique within the plan and counts from 0.
	WorkerId uint32 `protobuf:"varint,1,opt,name=worker_id,json=workerId,proto3" json:"worker_id,omitempty"`
	// core is the CPU that the worker pins to.
	Core uint32 `protobuf:"varint,2,opt,name=core,proto3" json:"core,omitempty"`
	// hosts lists the host ranges that the worker owns.
	Hosts []*HostRange `protobuf:"bytes,3,rep,name=hosts,proto3" json:"hosts,omitempty"`
	// rates lists the steady state target of each mix entry on this worker.
	Rates         []*WorkerRate `protobuf:"bytes,4,rep,name=rates,proto3" json:"rates,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *WorkerPlan) Reset() {
	*x = WorkerPlan{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[45]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *WorkerPlan) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*WorkerPlan) ProtoMessage() {}

func (x *WorkerPlan) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[45]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use WorkerPlan.ProtoReflect.Descriptor instead.
func (*WorkerPlan) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{45}
}

func (x *WorkerPlan) GetWorkerId() uint32 {
	if x != nil {
		return x.WorkerId
	}
	return 0
}

func (x *WorkerPlan) GetCore() uint32 {
	if x != nil {
		return x.Core
	}
	return 0
}

func (x *WorkerPlan) GetHosts() []*HostRange {
	if x != nil {
		return x.Hosts
	}
	return nil
}

func (x *WorkerPlan) GetRates() []*WorkerRate {
	if x != nil {
		return x.Rates
	}
	return nil
}

// HostRange is a contiguous range of hosts of one pool.
type HostRange struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// pool names a HostPoolSlice of the plan.
	Pool string `protobuf:"bytes,1,opt,name=pool,proto3" json:"pool,omitempty"`
	// offset is the pool index of the first host. The range must lie within
	// the slice of this agent.
	Offset uint32 `protobuf:"varint,2,opt,name=offset,proto3" json:"offset,omitempty"`
	// count is the number of hosts.
	Count         uint32 `protobuf:"varint,3,opt,name=count,proto3" json:"count,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *HostRange) Reset() {
	*x = HostRange{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[46]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *HostRange) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*HostRange) ProtoMessage() {}

func (x *HostRange) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[46]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use HostRange.ProtoReflect.Descriptor instead.
func (*HostRange) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{46}
}

func (x *HostRange) GetPool() string {
	if x != nil {
		return x.Pool
	}
	return ""
}

func (x *HostRange) GetOffset() uint32 {
	if x != nil {
		return x.Offset
	}
	return 0
}

func (x *HostRange) GetCount() uint32 {
	if x != nil {
		return x.Count
	}
	return 0
}

// WorkerRate is the steady state target of one mix entry on one worker. The
// load phases scale it over time.
type WorkerRate struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// mix_entry names a MixEntry of the plan.
	MixEntry string `protobuf:"bytes,1,opt,name=mix_entry,json=mixEntry,proto3" json:"mix_entry,omitempty"`
	// target is the rate or the concurrency, as the load objective requires.
	//
	// Types that are valid to be assigned to Target:
	//
	//	*WorkerRate_SessionsPerSecond
	//	*WorkerRate_ConcurrentSessions
	Target        isWorkerRate_Target `protobuf_oneof:"target"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *WorkerRate) Reset() {
	*x = WorkerRate{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[47]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *WorkerRate) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*WorkerRate) ProtoMessage() {}

func (x *WorkerRate) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[47]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use WorkerRate.ProtoReflect.Descriptor instead.
func (*WorkerRate) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{47}
}

func (x *WorkerRate) GetMixEntry() string {
	if x != nil {
		return x.MixEntry
	}
	return ""
}

func (x *WorkerRate) GetTarget() isWorkerRate_Target {
	if x != nil {
		return x.Target
	}
	return nil
}

func (x *WorkerRate) GetSessionsPerSecond() float64 {
	if x != nil {
		if x, ok := x.Target.(*WorkerRate_SessionsPerSecond); ok {
			return x.SessionsPerSecond
		}
	}
	return 0
}

func (x *WorkerRate) GetConcurrentSessions() uint32 {
	if x != nil {
		if x, ok := x.Target.(*WorkerRate_ConcurrentSessions); ok {
			return x.ConcurrentSessions
		}
	}
	return 0
}

type isWorkerRate_Target interface {
	isWorkerRate_Target()
}

type WorkerRate_SessionsPerSecond struct {
	// sessions_per_second is the session open rate.
	SessionsPerSecond float64 `protobuf:"fixed64,2,opt,name=sessions_per_second,json=sessionsPerSecond,proto3,oneof"`
}

type WorkerRate_ConcurrentSessions struct {
	// concurrent_sessions is the number of sessions kept open.
	ConcurrentSessions uint32 `protobuf:"varint,3,opt,name=concurrent_sessions,json=concurrentSessions,proto3,oneof"`
}

func (*WorkerRate_SessionsPerSecond) isWorkerRate_Target() {}

func (*WorkerRate_ConcurrentSessions) isWorkerRate_Target() {}

// LoadPlan holds the objective and the phases.
type LoadPlan struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// objective copies the objective type of the test configuration.
	Objective LoadObjective `protobuf:"varint,1,opt,name=objective,proto3,enum=fps.agent.v1.LoadObjective" json:"objective,omitempty"`
	// objective_value is the share of the objective value for this agent.
	ObjectiveValue float64 `protobuf:"fixed64,2,opt,name=objective_value,json=objectiveValue,proto3" json:"objective_value,omitempty"`
	// phases run in order.
	Phases        []*LoadPhase `protobuf:"bytes,3,rep,name=phases,proto3" json:"phases,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *LoadPlan) Reset() {
	*x = LoadPlan{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[48]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *LoadPlan) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*LoadPlan) ProtoMessage() {}

func (x *LoadPlan) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[48]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use LoadPlan.ProtoReflect.Descriptor instead.
func (*LoadPlan) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{48}
}

func (x *LoadPlan) GetObjective() LoadObjective {
	if x != nil {
		return x.Objective
	}
	return LoadObjective_LOAD_OBJECTIVE_UNSPECIFIED
}

func (x *LoadPlan) GetObjectiveValue() float64 {
	if x != nil {
		return x.ObjectiveValue
	}
	return 0
}

func (x *LoadPlan) GetPhases() []*LoadPhase {
	if x != nil {
		return x.Phases
	}
	return nil
}

// LoadPhase scales every worker rate over one time span.
type LoadPhase struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// name is the phase name from the test configuration.
	Name string `protobuf:"bytes,1,opt,name=name,proto3" json:"name,omitempty"`
	// duration is the length of the phase.
	Duration *durationpb.Duration `protobuf:"bytes,2,opt,name=duration,proto3" json:"duration,omitempty"`
	// shape selects how the fraction moves within the phase.
	Shape PhaseShape `protobuf:"varint,3,opt,name=shape,proto3,enum=fps.agent.v1.PhaseShape" json:"shape,omitempty"`
	// start_fraction is the fraction of the steady target at the phase start.
	StartFraction float64 `protobuf:"fixed64,4,opt,name=start_fraction,json=startFraction,proto3" json:"start_fraction,omitempty"`
	// end_fraction is the fraction of the steady target at the phase end.
	EndFraction float64 `protobuf:"fixed64,5,opt,name=end_fraction,json=endFraction,proto3" json:"end_fraction,omitempty"`
	// steps is the number of equal steps for PHASE_SHAPE_STEP.
	Steps         uint32 `protobuf:"varint,6,opt,name=steps,proto3" json:"steps,omitempty"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *LoadPhase) Reset() {
	*x = LoadPhase{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[49]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *LoadPhase) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*LoadPhase) ProtoMessage() {}

func (x *LoadPhase) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[49]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use LoadPhase.ProtoReflect.Descriptor instead.
func (*LoadPhase) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{49}
}

func (x *LoadPhase) GetName() string {
	if x != nil {
		return x.Name
	}
	return ""
}

func (x *LoadPhase) GetDuration() *durationpb.Duration {
	if x != nil {
		return x.Duration
	}
	return nil
}

func (x *LoadPhase) GetShape() PhaseShape {
	if x != nil {
		return x.Shape
	}
	return PhaseShape_PHASE_SHAPE_UNSPECIFIED
}

func (x *LoadPhase) GetStartFraction() float64 {
	if x != nil {
		return x.StartFraction
	}
	return 0
}

func (x *LoadPhase) GetEndFraction() float64 {
	if x != nil {
		return x.EndFraction
	}
	return 0
}

func (x *LoadPhase) GetSteps() uint32 {
	if x != nil {
		return x.Steps
	}
	return 0
}

// Criterion is one pass and fail rule.
type Criterion struct {
	state protoimpl.MessageState `protogen:"open.v1"`
	// metric is a metric name from contracts/metrics/catalog.yaml.
	Metric string `protobuf:"bytes,1,opt,name=metric,proto3" json:"metric,omitempty"`
	// op is the comparison.
	Op CriterionOp `protobuf:"varint,2,opt,name=op,proto3,enum=fps.agent.v1.CriterionOp" json:"op,omitempty"`
	// value is the threshold.
	Value float64 `protobuf:"fixed64,3,opt,name=value,proto3" json:"value,omitempty"`
	// labels select the series of the metric that the criterion checks, as the
	// where field of a test criterion does: a series counts when its labels equal
	// every entry given here. The side label names the client or the server side
	// of a process, with the values client and server. A criterion without a side
	// label counts the client side, or the server side in a plan without client
	// workers. Keys are label names that the metric catalog lists for the
	// metric. The map is empty for a criterion without a filter.
	Labels        map[string]string `protobuf:"bytes,4,rep,name=labels,proto3" json:"labels,omitempty" protobuf_key:"bytes,1,opt,name=key" protobuf_val:"bytes,2,opt,name=value"`
	unknownFields protoimpl.UnknownFields
	sizeCache     protoimpl.SizeCache
}

func (x *Criterion) Reset() {
	*x = Criterion{}
	mi := &file_fps_agent_v1_agent_proto_msgTypes[50]
	ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
	ms.StoreMessageInfo(mi)
}

func (x *Criterion) String() string {
	return protoimpl.X.MessageStringOf(x)
}

func (*Criterion) ProtoMessage() {}

func (x *Criterion) ProtoReflect() protoreflect.Message {
	mi := &file_fps_agent_v1_agent_proto_msgTypes[50]
	if x != nil {
		ms := protoimpl.X.MessageStateOf(protoimpl.Pointer(x))
		if ms.LoadMessageInfo() == nil {
			ms.StoreMessageInfo(mi)
		}
		return ms
	}
	return mi.MessageOf(x)
}

// Deprecated: Use Criterion.ProtoReflect.Descriptor instead.
func (*Criterion) Descriptor() ([]byte, []int) {
	return file_fps_agent_v1_agent_proto_rawDescGZIP(), []int{50}
}

func (x *Criterion) GetMetric() string {
	if x != nil {
		return x.Metric
	}
	return ""
}

func (x *Criterion) GetOp() CriterionOp {
	if x != nil {
		return x.Op
	}
	return CriterionOp_CRITERION_OP_UNSPECIFIED
}

func (x *Criterion) GetValue() float64 {
	if x != nil {
		return x.Value
	}
	return 0
}

func (x *Criterion) GetLabels() map[string]string {
	if x != nil {
		return x.Labels
	}
	return nil
}

var File_fps_agent_v1_agent_proto protoreflect.FileDescriptor

const file_fps_agent_v1_agent_proto_rawDesc = "" +
	"\n" +
	"\x18fps/agent/v1/agent.proto\x12\ffps.agent.v1\x1a\x1egoogle/protobuf/duration.proto\x1a\x1cgoogle/protobuf/struct.proto\x1a\x1fgoogle/protobuf/timestamp.proto\"\xb5\x01\n" +
	"\x0fRegisterRequest\x12\x19\n" +
	"\bagent_id\x18\x01 \x01(\tR\aagentId\x12>\n" +
	"\fcapabilities\x18\x02 \x01(\v2\x1a.fps.agent.v1.CapabilitiesR\fcapabilities\x12.\n" +
	"\x05state\x18\x03 \x01(\x0e2\x18.fps.agent.v1.AgentStateR\x05state\x12\x17\n" +
	"\aplan_id\x18\x04 \x01(\tR\x06planId\"\x89\x02\n" +
	"\x10RegisterResponse\x12#\n" +
	"\rcontroller_id\x18\x01 \x01(\tR\fcontrollerId\x12\x19\n" +
	"\bagent_id\x18\x02 \x01(\tR\aagentId\x12#\n" +
	"\rsession_token\x18\x03 \x01(\tR\fsessionToken\x12H\n" +
	"\x12heartbeat_interval\x18\x04 \x01(\v2\x19.google.protobuf.DurationR\x11heartbeatInterval\x12F\n" +
	"\x11heartbeat_timeout\x18\x05 \x01(\v2\x19.google.protobuf.DurationR\x10heartbeatTimeout\"\xa8\x04\n" +
	"\fCapabilities\x12#\n" +
	"\ragent_version\x18\x01 \x01(\tR\fagentVersion\x12\x1d\n" +
	"\n" +
	"engine_api\x18\x02 \x01(\tR\tengineApi\x121\n" +
	"\bbackends\x18\x03 \x03(\x0e2\x15.fps.agent.v1.BackendR\bbackends\x12\x14\n" +
	"\x05cores\x18\x04 \x01(\rR\x05cores\x12!\n" +
	"\fmemory_bytes\x18\x05 \x01(\x04R\vmemoryBytes\x12,\n" +
	"\x05ports\x18\x06 \x03(\v2\x16.fps.agent.v1.PortInfoR\x05ports\x121\n" +
	"\amodules\x18\a \x03(\v2\x17.fps.agent.v1.ModuleRefR\amodules\x12>\n" +
	"\x06labels\x18\b \x03(\v2&.fps.agent.v1.Capabilities.LabelsEntryR\x06labels\x12%\n" +
	"\x0ekernel_release\x18\t \x01(\tR\rkernelRelease\x12@\n" +
	"\x10selected_backend\x18\n" +
	" \x01(\x0e2\x15.fps.agent.v1.BackendR\x0fselectedBackend\x12#\n" +
	"\rtakes_modules\x18\v \x01(\bR\ftakesModules\x1a9\n" +
	"\vLabelsEntry\x12\x10\n" +
	"\x03key\x18\x01 \x01(\tR\x03key\x12\x14\n" +
	"\x05value\x18\x02 \x01(\tR\x05value:\x028\x01\"\xb8\x01\n" +
	"\bPortInfo\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x12\x16\n" +
	"\x06driver\x18\x02 \x01(\tR\x06driver\x12\x1d\n" +
	"\n" +
	"speed_mbps\x18\x03 \x01(\rR\tspeedMbps\x12\x10\n" +
	"\x03mac\x18\x04 \x01(\tR\x03mac\x12\x10\n" +
	"\x03mtu\x18\x05 \x01(\rR\x03mtu\x12=\n" +
	"\x0fxdp_driver_mode\x18\x06 \x01(\x0e2\x15.fps.agent.v1.XdpModeR\rxdpDriverMode\"\xf6\x01\n" +
	"\x0eSessionRequest\x12/\n" +
	"\x04open\x18\x01 \x01(\v2\x19.fps.agent.v1.SessionOpenH\x00R\x04open\x127\n" +
	"\theartbeat\x18\x02 \x01(\v2\x17.fps.agent.v1.HeartbeatH\x00R\theartbeat\x125\n" +
	"\x06result\x18\x03 \x01(\v2\x1b.fps.agent.v1.CommandResultH\x00R\x06result\x12;\n" +
	"\bsnapshot\x18\x04 \x01(\v2\x1d.fps.agent.v1.CounterSnapshotH\x00R\bsnapshotB\x06\n" +
	"\x04body\"\xbc\x04\n" +
	"\x0fSessionResponse\x12\x1d\n" +
	"\n" +
	"command_id\x18\x01 \x01(\x04R\tcommandId\x12A\n" +
	"\rheartbeat_ack\x18\x02 \x01(\v2\x1a.fps.agent.v1.HeartbeatAckH\x00R\fheartbeatAck\x128\n" +
	"\aprepare\x18\x03 \x01(\v2\x1c.fps.agent.v1.PrepareCommandH\x00R\aprepare\x122\n" +
	"\x05start\x18\x04 \x01(\v2\x1a.fps.agent.v1.StartCommandH\x00R\x05start\x12/\n" +
	"\x04stop\x18\x05 \x01(\v2\x19.fps.agent.v1.StopCommandH\x00R\x04stop\x12E\n" +
	"\fupdate_rates\x18\x06 \x01(\v2 .fps.agent.v1.UpdateRatesCommandH\x00R\vupdateRates\x12H\n" +
	"\rstart_capture\x18\a \x01(\v2!.fps.agent.v1.StartCaptureCommandH\x00R\fstartCapture\x12E\n" +
	"\fstop_capture\x18\b \x01(\v2 .fps.agent.v1.StopCaptureCommandH\x00R\vstopCapture\x12H\n" +
	"\rfetch_capture\x18\t \x01(\v2!.fps.agent.v1.FetchCaptureCommandH\x00R\ffetchCaptureB\x06\n" +
	"\x04body\"M\n" +
	"\vSessionOpen\x12\x19\n" +
	"\bagent_id\x18\x01 \x01(\tR\aagentId\x12#\n" +
	"\rsession_token\x18\x02 \x01(\tR\fsessionToken\"\x8d\x03\n" +
	"\tHeartbeat\x12\x1a\n" +
	"\bsequence\x18\x01 \x01(\x04R\bsequence\x12.\n" +
	"\x05state\x18\x02 \x01(\x0e2\x18.fps.agent.v1.AgentStateR\x05state\x12\x17\n" +
	"\aplan_id\x18\x03 \x01(\tR\x06planId\x12\x14\n" +
	"\x05phase\x18\x04 \x01(\tR\x05phase\x129\n" +
	"\n" +
	"agent_time\x18\x05 \x01(\v2\x1a.google.protobuf.TimestampR\tagentTime\x12\x18\n" +
	"\amessage\x18\x06 \x01(\tR\amessage\x126\n" +
	"\vrun_backend\x18\a \x01(\x0e2\x15.fps.agent.v1.BackendR\n" +
	"runBackend\x122\n" +
	"\trun_ports\x18\b \x03(\v2\x15.fps.agent.v1.RunPortR\brunPorts\x12D\n" +
	"\x0ffailure_samples\x18\t \x03(\v2\x1b.fps.agent.v1.FailureSampleR\x0efailureSamples\"\xce\x01\n" +
	"\rFailureSample\x12\x1b\n" +
	"\tmix_entry\x18\x01 \x01(\tR\bmixEntry\x12\x1a\n" +
	"\bscenario\x18\x02 \x01(\tR\bscenario\x12\x12\n" +
	"\x04flow\x18\x03 \x01(\tR\x04flow\x12\x12\n" +
	"\x04side\x18\x04 \x01(\tR\x04side\x12\x16\n" +
	"\x06action\x18\x05 \x01(\tR\x06action\x12\x16\n" +
	"\x06reason\x18\x06 \x01(\tR\x06reason\x12\x16\n" +
	"\x06detail\x18\a \x01(\tR\x06detail\x12\x14\n" +
	"\x05count\x18\b \x01(\rR\x05count\"v\n" +
	"\aRunPort\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x12%\n" +
	"\x0einterface_name\x18\x02 \x01(\tR\rinterfaceName\x120\n" +
	"\bxdp_mode\x18\x03 \x01(\x0e2\x15.fps.agent.v1.XdpModeR\axdpMode\"o\n" +
	"\fHeartbeatAck\x12\x1a\n" +
	"\bsequence\x18\x01 \x01(\x04R\bsequence\x12C\n" +
	"\x0fcontroller_time\x18\x02 \x01(\v2\x1a.google.protobuf.TimestampR\x0econtrollerTime\"\xda\x01\n" +
	"\x0ePrepareCommand\x12&\n" +
	"\x04plan\x18\x01 \x01(\v2\x12.fps.agent.v1.PlanR\x04plan\x12D\n" +
	"\x10counter_interval\x18\x02 \x01(\v2\x19.google.protobuf.DurationR\x0fcounterInterval\x12\x1d\n" +
	"\n" +
	"per_worker\x18\x03 \x01(\bR\tperWorker\x12;\n" +
	"\fmodule_trees\x18\x04 \x03(\v2\x18.fps.agent.v1.ModuleTreeR\vmoduleTrees\"V\n" +
	"\n" +
	"ModuleTree\x12\x16\n" +
	"\x06digest\x18\x01 \x01(\tR\x06digest\x12\x14\n" +
	"\x05files\x18\x02 \x01(\tR\x05files\x12\x1a\n" +
	"\bmanifest\x18\x03 \x01(\fR\bmanifest\"^\n" +
	"\fStartCommand\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x125\n" +
	"\bstart_at\x18\x02 \x01(\v2\x1a.google.protobuf.TimestampR\astartAt\"\x92\x01\n" +
	"\vStopCommand\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12*\n" +
	"\x04mode\x18\x02 \x01(\x0e2\x16.fps.agent.v1.StopModeR\x04mode\x12>\n" +
	"\rdrain_timeout\x18\x03 \x01(\v2\x19.google.protobuf.DurationR\fdrainTimeout\"]\n" +
	"\x12UpdateRatesCommand\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12.\n" +
	"\x05rates\x18\x02 \x03(\v2\x18.fps.agent.v1.RateUpdateR\x05rates\"\x98\x01\n" +
	"\n" +
	"RateUpdate\x12\x1b\n" +
	"\tmix_entry\x18\x01 \x01(\tR\bmixEntry\x120\n" +
	"\x13sessions_per_second\x18\x02 \x01(\x01H\x00R\x11sessionsPerSecond\x121\n" +
	"\x13concurrent_sessions\x18\x03 \x01(\rH\x00R\x12concurrentSessionsB\b\n" +
	"\x06target\"\xc9\x02\n" +
	"\x13StartCaptureCommand\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x02 \x01(\tR\tcaptureId\x12\x12\n" +
	"\x04port\x18\x03 \x01(\tR\x04port\x12\x16\n" +
	"\x06filter\x18\x04 \x01(\tR\x06filter\x12\x1f\n" +
	"\vsnap_length\x18\x05 \x01(\rR\n" +
	"snapLength\x12\x1b\n" +
	"\tmax_bytes\x18\x06 \x01(\x04R\bmaxBytes\x12<\n" +
	"\fmax_duration\x18\a \x01(\v2\x19.google.protobuf.DurationR\vmaxDuration\x12&\n" +
	"\x0fexport_tls_keys\x18\b \x01(\bR\rexportTlsKeys\x12*\n" +
	"\x11max_session_bytes\x18\t \x01(\x04R\x0fmaxSessionBytes\"L\n" +
	"\x12StopCaptureCommand\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x02 \x01(\tR\tcaptureId\"\xb9\x01\n" +
	"\x13FetchCaptureCommand\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x02 \x01(\tR\tcaptureId\x12!\n" +
	"\fstart_offset\x18\x03 \x01(\x04R\vstartOffset\x12\x1f\n" +
	"\vtransfer_id\x18\x04 \x01(\tR\n" +
	"transferId\x12&\n" +
	"\x0fmax_chunk_bytes\x18\x05 \x01(\rR\rmaxChunkBytes\"\xae\x01\n" +
	"\x12FetchCaptureResult\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x01 \x01(\tR\tcaptureId\x12\x1f\n" +
	"\vtransfer_id\x18\x02 \x01(\tR\n" +
	"transferId\x12\x1f\n" +
	"\vtotal_bytes\x18\x03 \x01(\x04R\n" +
	"totalBytes\x12\x16\n" +
	"\x06digest\x18\x04 \x01(\tR\x06digest\x12\x1f\n" +
	"\vchunk_bytes\x18\x05 \x01(\rR\n" +
	"chunkBytes\"\xb7\x01\n" +
	"\x14UploadCaptureRequest\x125\n" +
	"\x04open\x18\x01 \x01(\v2\x1f.fps.agent.v1.UploadCaptureOpenH\x00R\x04open\x122\n" +
	"\x05chunk\x18\x02 \x01(\v2\x1a.fps.agent.v1.CaptureChunkH\x00R\x05chunk\x12,\n" +
	"\x03end\x18\x03 \x01(\v2\x18.fps.agent.v1.CaptureEndH\x00R\x03endB\x06\n" +
	"\x04body\"\x9b\x01\n" +
	"\x11UploadCaptureOpen\x12\x1f\n" +
	"\vtransfer_id\x18\x01 \x01(\tR\n" +
	"transferId\x12#\n" +
	"\rsession_token\x18\x02 \x01(\tR\fsessionToken\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x03 \x01(\tR\tcaptureId\x12!\n" +
	"\fstart_offset\x18\x04 \x01(\x04R\vstartOffset\":\n" +
	"\fCaptureChunk\x12\x16\n" +
	"\x06offset\x18\x01 \x01(\x04R\x06offset\x12\x12\n" +
	"\x04data\x18\x02 \x01(\fR\x04data\"E\n" +
	"\n" +
	"CaptureEnd\x12\x1f\n" +
	"\vtotal_bytes\x18\x01 \x01(\x04R\n" +
	"totalBytes\x12\x16\n" +
	"\x06digest\x18\x02 \x01(\tR\x06digest\"\\\n" +
	"\x15UploadCaptureResponse\x12'\n" +
	"\x0freceived_offset\x18\x01 \x01(\x04R\x0ereceivedOffset\x12\x1a\n" +
	"\bverified\x18\x02 \x01(\bR\bverified\"\xa4\x04\n" +
	"\rCommandResult\x12\x1d\n" +
	"\n" +
	"command_id\x18\x01 \x01(\x04R\tcommandId\x120\n" +
	"\x05error\x18\x02 \x01(\v2\x1a.fps.agent.v1.CommandErrorR\x05error\x127\n" +
	"\aprepare\x18\x03 \x01(\v2\x1b.fps.agent.v1.PrepareResultH\x00R\aprepare\x121\n" +
	"\x05start\x18\x04 \x01(\v2\x19.fps.agent.v1.StartResultH\x00R\x05start\x12.\n" +
	"\x04stop\x18\x05 \x01(\v2\x18.fps.agent.v1.StopResultH\x00R\x04stop\x12D\n" +
	"\fupdate_rates\x18\x06 \x01(\v2\x1f.fps.agent.v1.UpdateRatesResultH\x00R\vupdateRates\x12G\n" +
	"\rstart_capture\x18\a \x01(\v2 .fps.agent.v1.StartCaptureResultH\x00R\fstartCapture\x12D\n" +
	"\fstop_capture\x18\b \x01(\v2\x1f.fps.agent.v1.StopCaptureResultH\x00R\vstopCapture\x12G\n" +
	"\rfetch_capture\x18\t \x01(\v2 .fps.agent.v1.FetchCaptureResultH\x00R\ffetchCaptureB\b\n" +
	"\x06result\"N\n" +
	"\x11UpdateRatesResult\x129\n" +
	"\n" +
	"applied_at\x18\x01 \x01(\v2\x1a.google.protobuf.TimestampR\tappliedAt\"n\n" +
	"\x12StartCaptureResult\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x01 \x01(\tR\tcaptureId\x129\n" +
	"\n" +
	"started_at\x18\x02 \x01(\v2\x1a.google.protobuf.TimestampR\tstartedAt\"\xfa\x05\n" +
	"\x11StopCaptureResult\x12\x1d\n" +
	"\n" +
	"capture_id\x18\x01 \x01(\tR\tcaptureId\x12\x18\n" +
	"\apackets\x18\x02 \x01(\x04R\apackets\x12\x14\n" +
	"\x05bytes\x18\x03 \x01(\x04R\x05bytes\x12\x18\n" +
	"\adropped\x18\x04 \x01(\x04R\adropped\x12\x16\n" +
	"\x06digest\x18\x05 \x01(\tR\x06digest\x12.\n" +
	"\x10dropped_overflow\x18\x06 \x01(\x04H\x00R\x0fdroppedOverflow\x88\x01\x01\x12.\n" +
	"\x10dropped_oversize\x18\a \x01(\x04H\x01R\x0fdroppedOversize\x88\x01\x01\x12#\n" +
	"\vcut_at_stop\x18\b \x01(\x04H\x02R\tcutAtStop\x88\x01\x01\x122\n" +
	"\x12sessions_truncated\x18\t \x01(\x04H\x03R\x11sessionsTruncated\x88\x01\x01\x12,\n" +
	"\x0fbytes_truncated\x18\n" +
	" \x01(\x04H\x04R\x0ebytesTruncated\x88\x01\x01\x123\n" +
	"\x13session_limit_bytes\x18\v \x01(\x04H\x05R\x11sessionLimitBytes\x88\x01\x01\x12=\n" +
	"\bended_by\x18\f \x01(\x0e2\x1d.fps.agent.v1.CaptureEndCauseH\x06R\aendedBy\x88\x01\x01\x12*\n" +
	"\x0edropped_memory\x18\r \x01(\x04H\aR\rdroppedMemory\x88\x01\x01\x12,\n" +
	"\x0fdropped_evicted\x18\x0e \x01(\x04H\bR\x0edroppedEvicted\x88\x01\x01B\x13\n" +
	"\x11_dropped_overflowB\x13\n" +
	"\x11_dropped_oversizeB\x0e\n" +
	"\f_cut_at_stopB\x15\n" +
	"\x13_sessions_truncatedB\x12\n" +
	"\x10_bytes_truncatedB\x16\n" +
	"\x14_session_limit_bytesB\v\n" +
	"\t_ended_byB\x11\n" +
	"\x0f_dropped_memoryB\x12\n" +
	"\x10_dropped_evicted\"U\n" +
	"\fCommandError\x12+\n" +
	"\x04code\x18\x01 \x01(\x0e2\x17.fps.agent.v1.ErrorCodeR\x04code\x12\x18\n" +
	"\amessage\x18\x02 \x01(\tR\amessage\"X\n" +
	"\rPrepareResult\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12.\n" +
	"\x05state\x18\x02 \x01(\x0e2\x18.fps.agent.v1.AgentStateR\x05state\"H\n" +
	"\vStartResult\x129\n" +
	"\n" +
	"started_at\x18\x01 \x01(\v2\x1a.google.protobuf.TimestampR\tstartedAt\"\x82\x01\n" +
	"\n" +
	"StopResult\x12.\n" +
	"\x05state\x18\x01 \x01(\x0e2\x18.fps.agent.v1.AgentStateR\x05state\x12D\n" +
	"\x0efinal_snapshot\x18\x02 \x01(\v2\x1d.fps.agent.v1.CounterSnapshotR\rfinalSnapshot\"\xd8\x02\n" +
	"\x0fCounterSnapshot\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12\x1a\n" +
	"\bsequence\x18\x02 \x01(\x04R\bsequence\x12.\n" +
	"\x04time\x18\x03 \x01(\v2\x1a.google.protobuf.TimestampR\x04time\x12\x14\n" +
	"\x05phase\x18\x04 \x01(\tR\x05phase\x12\x1b\n" +
	"\tworker_id\x18\x05 \x01(\rR\bworkerId\x12\x1c\n" +
	"\taggregate\x18\x06 \x01(\bR\taggregate\x12\x19\n" +
	"\bis_final\x18\a \x01(\bR\aisFinal\x126\n" +
	"\bcounters\x18\b \x03(\v2\x1a.fps.agent.v1.CounterValueR\bcounters\x12<\n" +
	"\n" +
	"histograms\x18\t \x03(\v2\x1c.fps.agent.v1.HistogramValueR\n" +
	"histograms\"\xda\x01\n" +
	"\fCounterValue\x12\x16\n" +
	"\x06metric\x18\x01 \x01(\tR\x06metric\x12>\n" +
	"\x06labels\x18\x02 \x03(\v2&.fps.agent.v1.CounterValue.LabelsEntryR\x06labels\x12\x16\n" +
	"\x05count\x18\x03 \x01(\x04H\x00R\x05count\x12\x16\n" +
	"\x05gauge\x18\x04 \x01(\x01H\x00R\x05gauge\x1a9\n" +
	"\vLabelsEntry\x12\x10\n" +
	"\x03key\x18\x01 \x01(\tR\x03key\x12\x14\n" +
	"\x05value\x18\x02 \x01(\tR\x05value:\x028\x01B\a\n" +
	"\x05value\"\xd2\x01\n" +
	"\x0eHistogramValue\x12\x16\n" +
	"\x06metric\x18\x01 \x01(\tR\x06metric\x12@\n" +
	"\x06labels\x18\x02 \x03(\v2(.fps.agent.v1.HistogramValue.LabelsEntryR\x06labels\x12\x14\n" +
	"\x05count\x18\x03 \x01(\x04R\x05count\x12\x15\n" +
	"\x06hdr_v2\x18\x04 \x01(\fR\x05hdrV2\x1a9\n" +
	"\vLabelsEntry\x12\x10\n" +
	"\x03key\x18\x01 \x01(\tR\x03key\x12\x14\n" +
	"\x05value\x18\x02 \x01(\tR\x05value:\x028\x01\"\xfe\x06\n" +
	"\x04Plan\x12\x17\n" +
	"\aplan_id\x18\x01 \x01(\tR\x06planId\x12\x15\n" +
	"\x06run_id\x18\x02 \x01(\tR\x05runId\x12\x19\n" +
	"\bagent_id\x18\x03 \x01(\tR\aagentId\x12\x1b\n" +
	"\ttest_name\x18\x04 \x01(\tR\btestName\x12\x1d\n" +
	"\n" +
	"engine_api\x18\x05 \x01(\tR\tengineApi\x12\x12\n" +
	"\x04seed\x18\x06 \x01(\x04R\x04seed\x122\n" +
	"\btopology\x18\a \x01(\x0e2\x16.fps.agent.v1.TopologyR\btopology\x12/\n" +
	"\abackend\x18\b \x01(\x0e2\x15.fps.agent.v1.BackendR\abackend\x121\n" +
	"\amodules\x18\t \x03(\v2\x17.fps.agent.v1.ModuleRefR\amodules\x12:\n" +
	"\tscenarios\x18\n" +
	" \x03(\v2\x1c.fps.agent.v1.ScenarioSourceR\tscenarios\x12(\n" +
	"\x03mix\x18\v \x03(\v2\x16.fps.agent.v1.MixEntryR\x03mix\x12/\n" +
	"\x05ports\x18\f \x03(\v2\x19.fps.agent.v1.PortBindingR\x05ports\x12:\n" +
	"\n" +
	"host_pools\x18\r \x03(\v2\x1b.fps.agent.v1.HostPoolSliceR\thostPools\x12G\n" +
	"\x10external_servers\x18\x0e \x03(\v2\x1c.fps.agent.v1.ExternalServerR\x0fexternalServers\x122\n" +
	"\aworkers\x18\x0f \x03(\v2\x18.fps.agent.v1.WorkerPlanR\aworkers\x12*\n" +
	"\x04load\x18\x10 \x01(\v2\x16.fps.agent.v1.LoadPlanR\x04load\x121\n" +
	"\x06warmup\x18\x11 \x01(\v2\x19.google.protobuf.DurationR\x06warmup\x123\n" +
	"\bcriteria\x18\x12 \x03(\v2\x17.fps.agent.v1.CriterionR\bcriteria\x12\x1f\n" +
	"\vagent_index\x18\x13 \x01(\rR\n" +
	"agentIndex\x12>\n" +
	"\rdrain_timeout\x18\x14 \x01(\v2\x19.google.protobuf.DurationR\fdrainTimeout\"\xce\x01\n" +
	"\tModuleRef\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x12\x18\n" +
	"\aversion\x18\x02 \x01(\tR\aversion\x12\x16\n" +
	"\x06digest\x18\x03 \x01(\tR\x06digest\x12\x1c\n" +
	"\tsignature\x18\x04 \x01(\fR\tsignature\x12(\n" +
	"\x10signature_key_id\x18\x05 \x01(\tR\x0esignatureKeyId\x123\n" +
	"\bsettings\x18\x06 \x01(\v2\x17.google.protobuf.StructR\bsettings\"j\n" +
	"\x0eScenarioSource\x12\x10\n" +
	"\x03ref\x18\x01 \x01(\tR\x03ref\x12\x16\n" +
	"\x06module\x18\x02 \x01(\tR\x06module\x12\x16\n" +
	"\x06source\x18\x03 \x01(\tR\x06source\x12\x16\n" +
	"\x06digest\x18\x04 \x01(\tR\x06digest\"\xc1\x01\n" +
	"\bMixEntry\x12\x0e\n" +
	"\x02id\x18\x01 \x01(\tR\x02id\x12\x1a\n" +
	"\bscenario\x18\x02 \x01(\tR\bscenario\x12\x16\n" +
	"\x06weight\x18\x03 \x01(\x01R\x06weight\x12/\n" +
	"\x06params\x18\x04 \x01(\v2\x17.google.protobuf.StructR\x06params\x12\x1f\n" +
	"\vclient_pool\x18\x05 \x01(\tR\n" +
	"clientPool\x12\x1f\n" +
	"\vserver_pool\x18\x06 \x01(\tR\n" +
	"serverPool\"Z\n" +
	"\vPortBinding\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x12%\n" +
	"\x0einterface_name\x18\x02 \x01(\tR\rinterfaceName\x12\x10\n" +
	"\x03mtu\x18\x03 \x01(\rR\x03mtu\"\x85\x03\n" +
	"\rHostPoolSlice\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x12\x12\n" +
	"\x04port\x18\x02 \x01(\tR\x04port\x12*\n" +
	"\x04role\x18\x03 \x01(\x0e2\x16.fps.agent.v1.HostRoleR\x04role\x12\x1f\n" +
	"\vipv4_prefix\x18\x04 \x01(\tR\n" +
	"ipv4Prefix\x12\x1f\n" +
	"\vipv6_prefix\x18\x05 \x01(\tR\n" +
	"ipv6Prefix\x12\x1d\n" +
	"\n" +
	"pool_count\x18\x06 \x01(\rR\tpoolCount\x12\x16\n" +
	"\x06offset\x18\a \x01(\rR\x06offset\x12\x14\n" +
	"\x05count\x18\b \x01(\rR\x05count\x12\x18\n" +
	"\agateway\x18\t \x01(\tR\agateway\x12\x12\n" +
	"\x04vlan\x18\n" +
	" \x01(\rR\x04vlan\x12\x19\n" +
	"\bmac_base\x18\v \x01(\tR\amacBase\x12\x1d\n" +
	"\n" +
	"os_profile\x18\f \x01(\tR\tosProfile\x12)\n" +
	"\x05dhcp4\x18\r \x01(\v2\x13.fps.agent.v1.Dhcp4R\x05dhcp4\"\a\n" +
	"\x05Dhcp4\"R\n" +
	"\x0eExternalServer\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x12\x18\n" +
	"\aaddress\x18\x02 \x01(\tR\aaddress\x12\x12\n" +
	"\x04port\x18\x03 \x01(\rR\x04port\"\x9c\x01\n" +
	"\n" +
	"WorkerPlan\x12\x1b\n" +
	"\tworker_id\x18\x01 \x01(\rR\bworkerId\x12\x12\n" +
	"\x04core\x18\x02 \x01(\rR\x04core\x12-\n" +
	"\x05hosts\x18\x03 \x03(\v2\x17.fps.agent.v1.HostRangeR\x05hosts\x12.\n" +
	"\x05rates\x18\x04 \x03(\v2\x18.fps.agent.v1.WorkerRateR\x05rates\"M\n" +
	"\tHostRange\x12\x12\n" +
	"\x04pool\x18\x01 \x01(\tR\x04pool\x12\x16\n" +
	"\x06offset\x18\x02 \x01(\rR\x06offset\x12\x14\n" +
	"\x05count\x18\x03 \x01(\rR\x05count\"\x98\x01\n" +
	"\n" +
	"WorkerRate\x12\x1b\n" +
	"\tmix_entry\x18\x01 \x01(\tR\bmixEntry\x120\n" +
	"\x13sessions_per_second\x18\x02 \x01(\x01H\x00R\x11sessionsPerSecond\x121\n" +
	"\x13concurrent_sessions\x18\x03 \x01(\rH\x00R\x12concurrentSessionsB\b\n" +
	"\x06target\"\x9f\x01\n" +
	"\bLoadPlan\x129\n" +
	"\tobjective\x18\x01 \x01(\x0e2\x1b.fps.agent.v1.LoadObjectiveR\tobjective\x12'\n" +
	"\x0fobjective_value\x18\x02 \x01(\x01R\x0eobjectiveValue\x12/\n" +
	"\x06phases\x18\x03 \x03(\v2\x17.fps.agent.v1.LoadPhaseR\x06phases\"\xe6\x01\n" +
	"\tLoadPhase\x12\x12\n" +
	"\x04name\x18\x01 \x01(\tR\x04name\x125\n" +
	"\bduration\x18\x02 \x01(\v2\x19.google.protobuf.DurationR\bduration\x12.\n" +
	"\x05shape\x18\x03 \x01(\x0e2\x18.fps.agent.v1.PhaseShapeR\x05shape\x12%\n" +
	"\x0estart_fraction\x18\x04 \x01(\x01R\rstartFraction\x12!\n" +
	"\fend_fraction\x18\x05 \x01(\x01R\vendFraction\x12\x14\n" +
	"\x05steps\x18\x06 \x01(\rR\x05steps\"\xdc\x01\n" +
	"\tCriterion\x12\x16\n" +
	"\x06metric\x18\x01 \x01(\tR\x06metric\x12)\n" +
	"\x02op\x18\x02 \x01(\x0e2\x19.fps.agent.v1.CriterionOpR\x02op\x12\x14\n" +
	"\x05value\x18\x03 \x01(\x01R\x05value\x12;\n" +
	"\x06labels\x18\x04 \x03(\v2#.fps.agent.v1.Criterion.LabelsEntryR\x06labels\x1a9\n" +
	"\vLabelsEntry\x12\x10\n" +
	"\x03key\x18\x01 \x01(\tR\x03key\x12\x14\n" +
	"\x05value\x18\x02 \x01(\tR\x05value:\x028\x01*\xd8\x01\n" +
	"\n" +
	"AgentState\x12\x1b\n" +
	"\x17AGENT_STATE_UNSPECIFIED\x10\x00\x12\x14\n" +
	"\x10AGENT_STATE_IDLE\x10\x01\x12\x19\n" +
	"\x15AGENT_STATE_PREPARING\x10\x02\x12\x18\n" +
	"\x14AGENT_STATE_PREPARED\x10\x03\x12\x17\n" +
	"\x13AGENT_STATE_RUNNING\x10\x04\x12\x18\n" +
	"\x14AGENT_STATE_STOPPING\x10\x05\x12\x17\n" +
	"\x13AGENT_STATE_STOPPED\x10\x06\x12\x16\n" +
	"\x12AGENT_STATE_FAILED\x10\a*\\\n" +
	"\aBackend\x12\x17\n" +
	"\x13BACKEND_UNSPECIFIED\x10\x00\x12\x12\n" +
	"\x0eBACKEND_KERNEL\x10\x01\x12\x12\n" +
	"\x0eBACKEND_AF_XDP\x10\x02\x12\x10\n" +
	"\fBACKEND_DPDK\x10\x03*f\n" +
	"\aXdpMode\x12\x18\n" +
	"\x14XDP_MODE_UNSPECIFIED\x10\x00\x12\x14\n" +
	"\x10XDP_MODE_GENERIC\x10\x01\x12\x13\n" +
	"\x0fXDP_MODE_NATIVE\x10\x02\x12\x16\n" +
	"\x12XDP_MODE_ZERO_COPY\x10\x03*l\n" +
	"\bTopology\x12\x18\n" +
	"\x14TOPOLOGY_UNSPECIFIED\x10\x00\x12\x14\n" +
	"\x10TOPOLOGY_APP_SIM\x10\x01\x12\x17\n" +
	"\x13TOPOLOGY_CLIENT_SIM\x10\x02\x12\x17\n" +
	"\x13TOPOLOGY_SERVER_SIM\x10\x03*Q\n" +
	"\bHostRole\x12\x19\n" +
	"\x15HOST_ROLE_UNSPECIFIED\x10\x00\x12\x14\n" +
	"\x10HOST_ROLE_CLIENT\x10\x01\x12\x14\n" +
	"\x10HOST_ROLE_SERVER\x10\x02*m\n" +
	"\n" +
	"PhaseShape\x12\x1b\n" +
	"\x17PHASE_SHAPE_UNSPECIFIED\x10\x00\x12\x14\n" +
	"\x10PHASE_SHAPE_HOLD\x10\x01\x12\x16\n" +
	"\x12PHASE_SHAPE_LINEAR\x10\x02\x12\x14\n" +
	"\x10PHASE_SHAPE_STEP\x10\x03*S\n" +
	"\bStopMode\x12\x19\n" +
	"\x15STOP_MODE_UNSPECIFIED\x10\x00\x12\x17\n" +
	"\x13STOP_MODE_RAMP_DOWN\x10\x01\x12\x13\n" +
	"\x0fSTOP_MODE_ABORT\x10\x02*\xa9\x01\n" +
	"\vCriterionOp\x12\x1c\n" +
	"\x18CRITERION_OP_UNSPECIFIED\x10\x00\x12\x13\n" +
	"\x0fCRITERION_OP_LT\x10\x01\x12\x13\n" +
	"\x0fCRITERION_OP_LE\x10\x02\x12\x13\n" +
	"\x0fCRITERION_OP_GT\x10\x03\x12\x13\n" +
	"\x0fCRITERION_OP_GE\x10\x04\x12\x13\n" +
	"\x0fCRITERION_OP_EQ\x10\x05\x12\x13\n" +
	"\x0fCRITERION_OP_NE\x10\x06*\xe0\x01\n" +
	"\tErrorCode\x12\x1a\n" +
	"\x16ERROR_CODE_UNSPECIFIED\x10\x00\x12\x1f\n" +
	"\x1bERROR_CODE_INVALID_ARGUMENT\x10\x03\x12\x18\n" +
	"\x14ERROR_CODE_NOT_FOUND\x10\x05\x12!\n" +
	"\x1dERROR_CODE_RESOURCE_EXHAUSTED\x10\b\x12\"\n" +
	"\x1eERROR_CODE_FAILED_PRECONDITION\x10\t\x12\x1c\n" +
	"\x18ERROR_CODE_UNIMPLEMENTED\x10\f\x12\x17\n" +
	"\x13ERROR_CODE_INTERNAL\x10\r*\xb4\x01\n" +
	"\x0fCaptureEndCause\x12!\n" +
	"\x1dCAPTURE_END_CAUSE_UNSPECIFIED\x10\x00\x12\x1a\n" +
	"\x16CAPTURE_END_CAUSE_STOP\x10\x01\x12\x1f\n" +
	"\x1bCAPTURE_END_CAUSE_MAX_BYTES\x10\x02\x12\"\n" +
	"\x1eCAPTURE_END_CAUSE_MAX_DURATION\x10\x03\x12\x1d\n" +
	"\x19CAPTURE_END_CAUSE_RUN_END\x10\x04*\xc6\x01\n" +
	"\rLoadObjective\x12\x1e\n" +
	"\x1aLOAD_OBJECTIVE_UNSPECIFIED\x10\x00\x12&\n" +
	"\"LOAD_OBJECTIVE_CONCURRENT_SESSIONS\x10\x01\x12&\n" +
	"\"LOAD_OBJECTIVE_SESSIONS_PER_SECOND\x10\x02\x12!\n" +
	"\x1dLOAD_OBJECTIVE_THROUGHPUT_BPS\x10\x03\x12\"\n" +
	"\x1eLOAD_OBJECTIVE_SIMULATED_USERS\x10\x042\x86\x02\n" +
	"\x11ControllerService\x12I\n" +
	"\bRegister\x12\x1d.fps.agent.v1.RegisterRequest\x1a\x1e.fps.agent.v1.RegisterResponse\x12J\n" +
	"\aSession\x12\x1c.fps.agent.v1.SessionRequest\x1a\x1d.fps.agent.v1.SessionResponse(\x010\x01\x12Z\n" +
	"\rUploadCapture\x12\".fps.agent.v1.UploadCaptureRequest\x1a#.fps.agent.v1.UploadCaptureResponse(\x01b\x06proto3"

var (
	file_fps_agent_v1_agent_proto_rawDescOnce sync.Once
	file_fps_agent_v1_agent_proto_rawDescData []byte
)

func file_fps_agent_v1_agent_proto_rawDescGZIP() []byte {
	file_fps_agent_v1_agent_proto_rawDescOnce.Do(func() {
		file_fps_agent_v1_agent_proto_rawDescData = protoimpl.X.CompressGZIP(unsafe.Slice(unsafe.StringData(file_fps_agent_v1_agent_proto_rawDesc), len(file_fps_agent_v1_agent_proto_rawDesc)))
	})
	return file_fps_agent_v1_agent_proto_rawDescData
}

var file_fps_agent_v1_agent_proto_enumTypes = make([]protoimpl.EnumInfo, 11)
var file_fps_agent_v1_agent_proto_msgTypes = make([]protoimpl.MessageInfo, 55)
var file_fps_agent_v1_agent_proto_goTypes = []any{
	(AgentState)(0),               // 0: fps.agent.v1.AgentState
	(Backend)(0),                  // 1: fps.agent.v1.Backend
	(XdpMode)(0),                  // 2: fps.agent.v1.XdpMode
	(Topology)(0),                 // 3: fps.agent.v1.Topology
	(HostRole)(0),                 // 4: fps.agent.v1.HostRole
	(PhaseShape)(0),               // 5: fps.agent.v1.PhaseShape
	(StopMode)(0),                 // 6: fps.agent.v1.StopMode
	(CriterionOp)(0),              // 7: fps.agent.v1.CriterionOp
	(ErrorCode)(0),                // 8: fps.agent.v1.ErrorCode
	(CaptureEndCause)(0),          // 9: fps.agent.v1.CaptureEndCause
	(LoadObjective)(0),            // 10: fps.agent.v1.LoadObjective
	(*RegisterRequest)(nil),       // 11: fps.agent.v1.RegisterRequest
	(*RegisterResponse)(nil),      // 12: fps.agent.v1.RegisterResponse
	(*Capabilities)(nil),          // 13: fps.agent.v1.Capabilities
	(*PortInfo)(nil),              // 14: fps.agent.v1.PortInfo
	(*SessionRequest)(nil),        // 15: fps.agent.v1.SessionRequest
	(*SessionResponse)(nil),       // 16: fps.agent.v1.SessionResponse
	(*SessionOpen)(nil),           // 17: fps.agent.v1.SessionOpen
	(*Heartbeat)(nil),             // 18: fps.agent.v1.Heartbeat
	(*FailureSample)(nil),         // 19: fps.agent.v1.FailureSample
	(*RunPort)(nil),               // 20: fps.agent.v1.RunPort
	(*HeartbeatAck)(nil),          // 21: fps.agent.v1.HeartbeatAck
	(*PrepareCommand)(nil),        // 22: fps.agent.v1.PrepareCommand
	(*ModuleTree)(nil),            // 23: fps.agent.v1.ModuleTree
	(*StartCommand)(nil),          // 24: fps.agent.v1.StartCommand
	(*StopCommand)(nil),           // 25: fps.agent.v1.StopCommand
	(*UpdateRatesCommand)(nil),    // 26: fps.agent.v1.UpdateRatesCommand
	(*RateUpdate)(nil),            // 27: fps.agent.v1.RateUpdate
	(*StartCaptureCommand)(nil),   // 28: fps.agent.v1.StartCaptureCommand
	(*StopCaptureCommand)(nil),    // 29: fps.agent.v1.StopCaptureCommand
	(*FetchCaptureCommand)(nil),   // 30: fps.agent.v1.FetchCaptureCommand
	(*FetchCaptureResult)(nil),    // 31: fps.agent.v1.FetchCaptureResult
	(*UploadCaptureRequest)(nil),  // 32: fps.agent.v1.UploadCaptureRequest
	(*UploadCaptureOpen)(nil),     // 33: fps.agent.v1.UploadCaptureOpen
	(*CaptureChunk)(nil),          // 34: fps.agent.v1.CaptureChunk
	(*CaptureEnd)(nil),            // 35: fps.agent.v1.CaptureEnd
	(*UploadCaptureResponse)(nil), // 36: fps.agent.v1.UploadCaptureResponse
	(*CommandResult)(nil),         // 37: fps.agent.v1.CommandResult
	(*UpdateRatesResult)(nil),     // 38: fps.agent.v1.UpdateRatesResult
	(*StartCaptureResult)(nil),    // 39: fps.agent.v1.StartCaptureResult
	(*StopCaptureResult)(nil),     // 40: fps.agent.v1.StopCaptureResult
	(*CommandError)(nil),          // 41: fps.agent.v1.CommandError
	(*PrepareResult)(nil),         // 42: fps.agent.v1.PrepareResult
	(*StartResult)(nil),           // 43: fps.agent.v1.StartResult
	(*StopResult)(nil),            // 44: fps.agent.v1.StopResult
	(*CounterSnapshot)(nil),       // 45: fps.agent.v1.CounterSnapshot
	(*CounterValue)(nil),          // 46: fps.agent.v1.CounterValue
	(*HistogramValue)(nil),        // 47: fps.agent.v1.HistogramValue
	(*Plan)(nil),                  // 48: fps.agent.v1.Plan
	(*ModuleRef)(nil),             // 49: fps.agent.v1.ModuleRef
	(*ScenarioSource)(nil),        // 50: fps.agent.v1.ScenarioSource
	(*MixEntry)(nil),              // 51: fps.agent.v1.MixEntry
	(*PortBinding)(nil),           // 52: fps.agent.v1.PortBinding
	(*HostPoolSlice)(nil),         // 53: fps.agent.v1.HostPoolSlice
	(*Dhcp4)(nil),                 // 54: fps.agent.v1.Dhcp4
	(*ExternalServer)(nil),        // 55: fps.agent.v1.ExternalServer
	(*WorkerPlan)(nil),            // 56: fps.agent.v1.WorkerPlan
	(*HostRange)(nil),             // 57: fps.agent.v1.HostRange
	(*WorkerRate)(nil),            // 58: fps.agent.v1.WorkerRate
	(*LoadPlan)(nil),              // 59: fps.agent.v1.LoadPlan
	(*LoadPhase)(nil),             // 60: fps.agent.v1.LoadPhase
	(*Criterion)(nil),             // 61: fps.agent.v1.Criterion
	nil,                           // 62: fps.agent.v1.Capabilities.LabelsEntry
	nil,                           // 63: fps.agent.v1.CounterValue.LabelsEntry
	nil,                           // 64: fps.agent.v1.HistogramValue.LabelsEntry
	nil,                           // 65: fps.agent.v1.Criterion.LabelsEntry
	(*durationpb.Duration)(nil),   // 66: google.protobuf.Duration
	(*timestamppb.Timestamp)(nil), // 67: google.protobuf.Timestamp
	(*structpb.Struct)(nil),       // 68: google.protobuf.Struct
}
var file_fps_agent_v1_agent_proto_depIdxs = []int32{
	13, // 0: fps.agent.v1.RegisterRequest.capabilities:type_name -> fps.agent.v1.Capabilities
	0,  // 1: fps.agent.v1.RegisterRequest.state:type_name -> fps.agent.v1.AgentState
	66, // 2: fps.agent.v1.RegisterResponse.heartbeat_interval:type_name -> google.protobuf.Duration
	66, // 3: fps.agent.v1.RegisterResponse.heartbeat_timeout:type_name -> google.protobuf.Duration
	1,  // 4: fps.agent.v1.Capabilities.backends:type_name -> fps.agent.v1.Backend
	14, // 5: fps.agent.v1.Capabilities.ports:type_name -> fps.agent.v1.PortInfo
	49, // 6: fps.agent.v1.Capabilities.modules:type_name -> fps.agent.v1.ModuleRef
	62, // 7: fps.agent.v1.Capabilities.labels:type_name -> fps.agent.v1.Capabilities.LabelsEntry
	1,  // 8: fps.agent.v1.Capabilities.selected_backend:type_name -> fps.agent.v1.Backend
	2,  // 9: fps.agent.v1.PortInfo.xdp_driver_mode:type_name -> fps.agent.v1.XdpMode
	17, // 10: fps.agent.v1.SessionRequest.open:type_name -> fps.agent.v1.SessionOpen
	18, // 11: fps.agent.v1.SessionRequest.heartbeat:type_name -> fps.agent.v1.Heartbeat
	37, // 12: fps.agent.v1.SessionRequest.result:type_name -> fps.agent.v1.CommandResult
	45, // 13: fps.agent.v1.SessionRequest.snapshot:type_name -> fps.agent.v1.CounterSnapshot
	21, // 14: fps.agent.v1.SessionResponse.heartbeat_ack:type_name -> fps.agent.v1.HeartbeatAck
	22, // 15: fps.agent.v1.SessionResponse.prepare:type_name -> fps.agent.v1.PrepareCommand
	24, // 16: fps.agent.v1.SessionResponse.start:type_name -> fps.agent.v1.StartCommand
	25, // 17: fps.agent.v1.SessionResponse.stop:type_name -> fps.agent.v1.StopCommand
	26, // 18: fps.agent.v1.SessionResponse.update_rates:type_name -> fps.agent.v1.UpdateRatesCommand
	28, // 19: fps.agent.v1.SessionResponse.start_capture:type_name -> fps.agent.v1.StartCaptureCommand
	29, // 20: fps.agent.v1.SessionResponse.stop_capture:type_name -> fps.agent.v1.StopCaptureCommand
	30, // 21: fps.agent.v1.SessionResponse.fetch_capture:type_name -> fps.agent.v1.FetchCaptureCommand
	0,  // 22: fps.agent.v1.Heartbeat.state:type_name -> fps.agent.v1.AgentState
	67, // 23: fps.agent.v1.Heartbeat.agent_time:type_name -> google.protobuf.Timestamp
	1,  // 24: fps.agent.v1.Heartbeat.run_backend:type_name -> fps.agent.v1.Backend
	20, // 25: fps.agent.v1.Heartbeat.run_ports:type_name -> fps.agent.v1.RunPort
	19, // 26: fps.agent.v1.Heartbeat.failure_samples:type_name -> fps.agent.v1.FailureSample
	2,  // 27: fps.agent.v1.RunPort.xdp_mode:type_name -> fps.agent.v1.XdpMode
	67, // 28: fps.agent.v1.HeartbeatAck.controller_time:type_name -> google.protobuf.Timestamp
	48, // 29: fps.agent.v1.PrepareCommand.plan:type_name -> fps.agent.v1.Plan
	66, // 30: fps.agent.v1.PrepareCommand.counter_interval:type_name -> google.protobuf.Duration
	23, // 31: fps.agent.v1.PrepareCommand.module_trees:type_name -> fps.agent.v1.ModuleTree
	67, // 32: fps.agent.v1.StartCommand.start_at:type_name -> google.protobuf.Timestamp
	6,  // 33: fps.agent.v1.StopCommand.mode:type_name -> fps.agent.v1.StopMode
	66, // 34: fps.agent.v1.StopCommand.drain_timeout:type_name -> google.protobuf.Duration
	27, // 35: fps.agent.v1.UpdateRatesCommand.rates:type_name -> fps.agent.v1.RateUpdate
	66, // 36: fps.agent.v1.StartCaptureCommand.max_duration:type_name -> google.protobuf.Duration
	33, // 37: fps.agent.v1.UploadCaptureRequest.open:type_name -> fps.agent.v1.UploadCaptureOpen
	34, // 38: fps.agent.v1.UploadCaptureRequest.chunk:type_name -> fps.agent.v1.CaptureChunk
	35, // 39: fps.agent.v1.UploadCaptureRequest.end:type_name -> fps.agent.v1.CaptureEnd
	41, // 40: fps.agent.v1.CommandResult.error:type_name -> fps.agent.v1.CommandError
	42, // 41: fps.agent.v1.CommandResult.prepare:type_name -> fps.agent.v1.PrepareResult
	43, // 42: fps.agent.v1.CommandResult.start:type_name -> fps.agent.v1.StartResult
	44, // 43: fps.agent.v1.CommandResult.stop:type_name -> fps.agent.v1.StopResult
	38, // 44: fps.agent.v1.CommandResult.update_rates:type_name -> fps.agent.v1.UpdateRatesResult
	39, // 45: fps.agent.v1.CommandResult.start_capture:type_name -> fps.agent.v1.StartCaptureResult
	40, // 46: fps.agent.v1.CommandResult.stop_capture:type_name -> fps.agent.v1.StopCaptureResult
	31, // 47: fps.agent.v1.CommandResult.fetch_capture:type_name -> fps.agent.v1.FetchCaptureResult
	67, // 48: fps.agent.v1.UpdateRatesResult.applied_at:type_name -> google.protobuf.Timestamp
	67, // 49: fps.agent.v1.StartCaptureResult.started_at:type_name -> google.protobuf.Timestamp
	9,  // 50: fps.agent.v1.StopCaptureResult.ended_by:type_name -> fps.agent.v1.CaptureEndCause
	8,  // 51: fps.agent.v1.CommandError.code:type_name -> fps.agent.v1.ErrorCode
	0,  // 52: fps.agent.v1.PrepareResult.state:type_name -> fps.agent.v1.AgentState
	67, // 53: fps.agent.v1.StartResult.started_at:type_name -> google.protobuf.Timestamp
	0,  // 54: fps.agent.v1.StopResult.state:type_name -> fps.agent.v1.AgentState
	45, // 55: fps.agent.v1.StopResult.final_snapshot:type_name -> fps.agent.v1.CounterSnapshot
	67, // 56: fps.agent.v1.CounterSnapshot.time:type_name -> google.protobuf.Timestamp
	46, // 57: fps.agent.v1.CounterSnapshot.counters:type_name -> fps.agent.v1.CounterValue
	47, // 58: fps.agent.v1.CounterSnapshot.histograms:type_name -> fps.agent.v1.HistogramValue
	63, // 59: fps.agent.v1.CounterValue.labels:type_name -> fps.agent.v1.CounterValue.LabelsEntry
	64, // 60: fps.agent.v1.HistogramValue.labels:type_name -> fps.agent.v1.HistogramValue.LabelsEntry
	3,  // 61: fps.agent.v1.Plan.topology:type_name -> fps.agent.v1.Topology
	1,  // 62: fps.agent.v1.Plan.backend:type_name -> fps.agent.v1.Backend
	49, // 63: fps.agent.v1.Plan.modules:type_name -> fps.agent.v1.ModuleRef
	50, // 64: fps.agent.v1.Plan.scenarios:type_name -> fps.agent.v1.ScenarioSource
	51, // 65: fps.agent.v1.Plan.mix:type_name -> fps.agent.v1.MixEntry
	52, // 66: fps.agent.v1.Plan.ports:type_name -> fps.agent.v1.PortBinding
	53, // 67: fps.agent.v1.Plan.host_pools:type_name -> fps.agent.v1.HostPoolSlice
	55, // 68: fps.agent.v1.Plan.external_servers:type_name -> fps.agent.v1.ExternalServer
	56, // 69: fps.agent.v1.Plan.workers:type_name -> fps.agent.v1.WorkerPlan
	59, // 70: fps.agent.v1.Plan.load:type_name -> fps.agent.v1.LoadPlan
	66, // 71: fps.agent.v1.Plan.warmup:type_name -> google.protobuf.Duration
	61, // 72: fps.agent.v1.Plan.criteria:type_name -> fps.agent.v1.Criterion
	66, // 73: fps.agent.v1.Plan.drain_timeout:type_name -> google.protobuf.Duration
	68, // 74: fps.agent.v1.ModuleRef.settings:type_name -> google.protobuf.Struct
	68, // 75: fps.agent.v1.MixEntry.params:type_name -> google.protobuf.Struct
	4,  // 76: fps.agent.v1.HostPoolSlice.role:type_name -> fps.agent.v1.HostRole
	54, // 77: fps.agent.v1.HostPoolSlice.dhcp4:type_name -> fps.agent.v1.Dhcp4
	57, // 78: fps.agent.v1.WorkerPlan.hosts:type_name -> fps.agent.v1.HostRange
	58, // 79: fps.agent.v1.WorkerPlan.rates:type_name -> fps.agent.v1.WorkerRate
	10, // 80: fps.agent.v1.LoadPlan.objective:type_name -> fps.agent.v1.LoadObjective
	60, // 81: fps.agent.v1.LoadPlan.phases:type_name -> fps.agent.v1.LoadPhase
	66, // 82: fps.agent.v1.LoadPhase.duration:type_name -> google.protobuf.Duration
	5,  // 83: fps.agent.v1.LoadPhase.shape:type_name -> fps.agent.v1.PhaseShape
	7,  // 84: fps.agent.v1.Criterion.op:type_name -> fps.agent.v1.CriterionOp
	65, // 85: fps.agent.v1.Criterion.labels:type_name -> fps.agent.v1.Criterion.LabelsEntry
	11, // 86: fps.agent.v1.ControllerService.Register:input_type -> fps.agent.v1.RegisterRequest
	15, // 87: fps.agent.v1.ControllerService.Session:input_type -> fps.agent.v1.SessionRequest
	32, // 88: fps.agent.v1.ControllerService.UploadCapture:input_type -> fps.agent.v1.UploadCaptureRequest
	12, // 89: fps.agent.v1.ControllerService.Register:output_type -> fps.agent.v1.RegisterResponse
	16, // 90: fps.agent.v1.ControllerService.Session:output_type -> fps.agent.v1.SessionResponse
	36, // 91: fps.agent.v1.ControllerService.UploadCapture:output_type -> fps.agent.v1.UploadCaptureResponse
	89, // [89:92] is the sub-list for method output_type
	86, // [86:89] is the sub-list for method input_type
	86, // [86:86] is the sub-list for extension type_name
	86, // [86:86] is the sub-list for extension extendee
	0,  // [0:86] is the sub-list for field type_name
}

func init() { file_fps_agent_v1_agent_proto_init() }
func file_fps_agent_v1_agent_proto_init() {
	if File_fps_agent_v1_agent_proto != nil {
		return
	}
	file_fps_agent_v1_agent_proto_msgTypes[4].OneofWrappers = []any{
		(*SessionRequest_Open)(nil),
		(*SessionRequest_Heartbeat)(nil),
		(*SessionRequest_Result)(nil),
		(*SessionRequest_Snapshot)(nil),
	}
	file_fps_agent_v1_agent_proto_msgTypes[5].OneofWrappers = []any{
		(*SessionResponse_HeartbeatAck)(nil),
		(*SessionResponse_Prepare)(nil),
		(*SessionResponse_Start)(nil),
		(*SessionResponse_Stop)(nil),
		(*SessionResponse_UpdateRates)(nil),
		(*SessionResponse_StartCapture)(nil),
		(*SessionResponse_StopCapture)(nil),
		(*SessionResponse_FetchCapture)(nil),
	}
	file_fps_agent_v1_agent_proto_msgTypes[16].OneofWrappers = []any{
		(*RateUpdate_SessionsPerSecond)(nil),
		(*RateUpdate_ConcurrentSessions)(nil),
	}
	file_fps_agent_v1_agent_proto_msgTypes[21].OneofWrappers = []any{
		(*UploadCaptureRequest_Open)(nil),
		(*UploadCaptureRequest_Chunk)(nil),
		(*UploadCaptureRequest_End)(nil),
	}
	file_fps_agent_v1_agent_proto_msgTypes[26].OneofWrappers = []any{
		(*CommandResult_Prepare)(nil),
		(*CommandResult_Start)(nil),
		(*CommandResult_Stop)(nil),
		(*CommandResult_UpdateRates)(nil),
		(*CommandResult_StartCapture)(nil),
		(*CommandResult_StopCapture)(nil),
		(*CommandResult_FetchCapture)(nil),
	}
	file_fps_agent_v1_agent_proto_msgTypes[29].OneofWrappers = []any{}
	file_fps_agent_v1_agent_proto_msgTypes[35].OneofWrappers = []any{
		(*CounterValue_Count)(nil),
		(*CounterValue_Gauge)(nil),
	}
	file_fps_agent_v1_agent_proto_msgTypes[47].OneofWrappers = []any{
		(*WorkerRate_SessionsPerSecond)(nil),
		(*WorkerRate_ConcurrentSessions)(nil),
	}
	type x struct{}
	out := protoimpl.TypeBuilder{
		File: protoimpl.DescBuilder{
			GoPackagePath: reflect.TypeOf(x{}).PkgPath(),
			RawDescriptor: unsafe.Slice(unsafe.StringData(file_fps_agent_v1_agent_proto_rawDesc), len(file_fps_agent_v1_agent_proto_rawDesc)),
			NumEnums:      11,
			NumMessages:   55,
			NumExtensions: 0,
			NumServices:   1,
		},
		GoTypes:           file_fps_agent_v1_agent_proto_goTypes,
		DependencyIndexes: file_fps_agent_v1_agent_proto_depIdxs,
		EnumInfos:         file_fps_agent_v1_agent_proto_enumTypes,
		MessageInfos:      file_fps_agent_v1_agent_proto_msgTypes,
	}.Build()
	File_fps_agent_v1_agent_proto = out.File
	file_fps_agent_v1_agent_proto_goTypes = nil
	file_fps_agent_v1_agent_proto_depIdxs = nil
}
