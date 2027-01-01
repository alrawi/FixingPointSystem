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

// Code generated by protoc-gen-go-grpc. DO NOT EDIT.
// versions:
// - protoc-gen-go-grpc v1.5.1
// - protoc             (unknown)
// source: fps/agent/v1/agent.proto

package agentpb

import (
	context "context"
	grpc "google.golang.org/grpc"
	codes "google.golang.org/grpc/codes"
	status "google.golang.org/grpc/status"
)

// This is a compile-time assertion to ensure that this generated file
// is compatible with the grpc package it is being compiled against.
// Requires gRPC-Go v1.64.0 or later.
const _ = grpc.SupportPackageIsVersion9

const (
	ControllerService_Register_FullMethodName      = "/fps.agent.v1.ControllerService/Register"
	ControllerService_Session_FullMethodName       = "/fps.agent.v1.ControllerService/Session"
	ControllerService_UploadCapture_FullMethodName = "/fps.agent.v1.ControllerService/UploadCapture"
)

// ControllerServiceClient is the client API for ControllerService service.
//
// For semantics around ctx use and closing/ending streaming RPCs, please refer to https://pkg.go.dev/google.golang.org/grpc/?tab=doc#ClientConn.NewStream.
//
// ControllerService is the control surface that the controller offers to
// agents. The controller serves it, and every agent is a client that dials
// the controller address from its configuration.
type ControllerServiceClient interface {
	// Register announces the agent with its capabilities and its current state
	// and returns the session parameters. The agent identity comes from its
	// client certificate and must equal RegisterRequest.agent_id. A repeated
	// call for the same identity is idempotent and replaces the earlier
	// session token, which is how an agent resumes after a lost connection.
	Register(ctx context.Context, in *RegisterRequest, opts ...grpc.CallOption) (*RegisterResponse, error)
	// Session carries all control traffic of one registered agent. The first
	// message from the agent is SessionRequest.open with the token that
	// Register returned. The controller then sends commands and heartbeat
	// acknowledgements, and the agent sends heartbeats, command results, and
	// counter snapshots. At most one session per agent is open. A new session
	// for the same agent ends the older one with ABORTED.
	Session(ctx context.Context, opts ...grpc.CallOption) (grpc.BidiStreamingClient[SessionRequest, SessionResponse], error)
	// UploadCapture carries the bytes of one finished capture file from the
	// agent to the controller. The controller cannot call the agent, so the
	// agent starts this call itself, on the connection that carries Session,
	// after it answered a FetchCaptureCommand. The call is a separate HTTP/2
	// stream, so its flow control does not hold up heartbeats on Session. The
	// first request is open, the next requests are chunks in ascending offset
	// order, and the last request is end. The controller answers once, after
	// it read end. The agent identity comes from the client certificate, as for
	// Session. A call whose transfer_id the controller did not issue, or
	// already served, ends with NOT_FOUND, and a second concurrent call with one
	// transfer_id ends with ALREADY_EXISTS. A transfer ends with ABORTED when its
	// session ends.
	UploadCapture(ctx context.Context, opts ...grpc.CallOption) (grpc.ClientStreamingClient[UploadCaptureRequest, UploadCaptureResponse], error)
}

type controllerServiceClient struct {
	cc grpc.ClientConnInterface
}

func NewControllerServiceClient(cc grpc.ClientConnInterface) ControllerServiceClient {
	return &controllerServiceClient{cc}
}

func (c *controllerServiceClient) Register(ctx context.Context, in *RegisterRequest, opts ...grpc.CallOption) (*RegisterResponse, error) {
	cOpts := append([]grpc.CallOption{grpc.StaticMethod()}, opts...)
	out := new(RegisterResponse)
	err := c.cc.Invoke(ctx, ControllerService_Register_FullMethodName, in, out, cOpts...)
	if err != nil {
		return nil, err
	}
	return out, nil
}

func (c *controllerServiceClient) Session(ctx context.Context, opts ...grpc.CallOption) (grpc.BidiStreamingClient[SessionRequest, SessionResponse], error) {
	cOpts := append([]grpc.CallOption{grpc.StaticMethod()}, opts...)
	stream, err := c.cc.NewStream(ctx, &ControllerService_ServiceDesc.Streams[0], ControllerService_Session_FullMethodName, cOpts...)
	if err != nil {
		return nil, err
	}
	x := &grpc.GenericClientStream[SessionRequest, SessionResponse]{ClientStream: stream}
	return x, nil
}

// This type alias is provided for backwards compatibility with existing code that references the prior non-generic stream type by name.
type ControllerService_SessionClient = grpc.BidiStreamingClient[SessionRequest, SessionResponse]

func (c *controllerServiceClient) UploadCapture(ctx context.Context, opts ...grpc.CallOption) (grpc.ClientStreamingClient[UploadCaptureRequest, UploadCaptureResponse], error) {
	cOpts := append([]grpc.CallOption{grpc.StaticMethod()}, opts...)
	stream, err := c.cc.NewStream(ctx, &ControllerService_ServiceDesc.Streams[1], ControllerService_UploadCapture_FullMethodName, cOpts...)
	if err != nil {
		return nil, err
	}
	x := &grpc.GenericClientStream[UploadCaptureRequest, UploadCaptureResponse]{ClientStream: stream}
	return x, nil
}

// This type alias is provided for backwards compatibility with existing code that references the prior non-generic stream type by name.
type ControllerService_UploadCaptureClient = grpc.ClientStreamingClient[UploadCaptureRequest, UploadCaptureResponse]

// ControllerServiceServer is the server API for ControllerService service.
// All implementations must embed UnimplementedControllerServiceServer
// for forward compatibility.
//
// ControllerService is the control surface that the controller offers to
// agents. The controller serves it, and every agent is a client that dials
// the controller address from its configuration.
type ControllerServiceServer interface {
	// Register announces the agent with its capabilities and its current state
	// and returns the session parameters. The agent identity comes from its
	// client certificate and must equal RegisterRequest.agent_id. A repeated
	// call for the same identity is idempotent and replaces the earlier
	// session token, which is how an agent resumes after a lost connection.
	Register(context.Context, *RegisterRequest) (*RegisterResponse, error)
	// Session carries all control traffic of one registered agent. The first
	// message from the agent is SessionRequest.open with the token that
	// Register returned. The controller then sends commands and heartbeat
	// acknowledgements, and the agent sends heartbeats, command results, and
	// counter snapshots. At most one session per agent is open. A new session
	// for the same agent ends the older one with ABORTED.
	Session(grpc.BidiStreamingServer[SessionRequest, SessionResponse]) error
	// UploadCapture carries the bytes of one finished capture file from the
	// agent to the controller. The controller cannot call the agent, so the
	// agent starts this call itself, on the connection that carries Session,
	// after it answered a FetchCaptureCommand. The call is a separate HTTP/2
	// stream, so its flow control does not hold up heartbeats on Session. The
	// first request is open, the next requests are chunks in ascending offset
	// order, and the last request is end. The controller answers once, after
	// it read end. The agent identity comes from the client certificate, as for
	// Session. A call whose transfer_id the controller did not issue, or
	// already served, ends with NOT_FOUND, and a second concurrent call with one
	// transfer_id ends with ALREADY_EXISTS. A transfer ends with ABORTED when its
	// session ends.
	UploadCapture(grpc.ClientStreamingServer[UploadCaptureRequest, UploadCaptureResponse]) error
	mustEmbedUnimplementedControllerServiceServer()
}

// UnimplementedControllerServiceServer must be embedded to have
// forward compatible implementations.
//
// NOTE: this should be embedded by value instead of pointer to avoid a nil
// pointer dereference when methods are called.
type UnimplementedControllerServiceServer struct{}

func (UnimplementedControllerServiceServer) Register(context.Context, *RegisterRequest) (*RegisterResponse, error) {
	return nil, status.Errorf(codes.Unimplemented, "method Register not implemented")
}
func (UnimplementedControllerServiceServer) Session(grpc.BidiStreamingServer[SessionRequest, SessionResponse]) error {
	return status.Errorf(codes.Unimplemented, "method Session not implemented")
}
func (UnimplementedControllerServiceServer) UploadCapture(grpc.ClientStreamingServer[UploadCaptureRequest, UploadCaptureResponse]) error {
	return status.Errorf(codes.Unimplemented, "method UploadCapture not implemented")
}
func (UnimplementedControllerServiceServer) mustEmbedUnimplementedControllerServiceServer() {}
func (UnimplementedControllerServiceServer) testEmbeddedByValue()                           {}

// UnsafeControllerServiceServer may be embedded to opt out of forward compatibility for this service.
// Use of this interface is not recommended, as added methods to ControllerServiceServer will
// result in compilation errors.
type UnsafeControllerServiceServer interface {
	mustEmbedUnimplementedControllerServiceServer()
}

func RegisterControllerServiceServer(s grpc.ServiceRegistrar, srv ControllerServiceServer) {
	// If the following call pancis, it indicates UnimplementedControllerServiceServer was
	// embedded by pointer and is nil.  This will cause panics if an
	// unimplemented method is ever invoked, so we test this at initialization
	// time to prevent it from happening at runtime later due to I/O.
	if t, ok := srv.(interface{ testEmbeddedByValue() }); ok {
		t.testEmbeddedByValue()
	}
	s.RegisterService(&ControllerService_ServiceDesc, srv)
}

func _ControllerService_Register_Handler(srv interface{}, ctx context.Context, dec func(interface{}) error, interceptor grpc.UnaryServerInterceptor) (interface{}, error) {
	in := new(RegisterRequest)
	if err := dec(in); err != nil {
		return nil, err
	}
	if interceptor == nil {
		return srv.(ControllerServiceServer).Register(ctx, in)
	}
	info := &grpc.UnaryServerInfo{
		Server:     srv,
		FullMethod: ControllerService_Register_FullMethodName,
	}
	handler := func(ctx context.Context, req interface{}) (interface{}, error) {
		return srv.(ControllerServiceServer).Register(ctx, req.(*RegisterRequest))
	}
	return interceptor(ctx, in, info, handler)
}

func _ControllerService_Session_Handler(srv interface{}, stream grpc.ServerStream) error {
	return srv.(ControllerServiceServer).Session(&grpc.GenericServerStream[SessionRequest, SessionResponse]{ServerStream: stream})
}

// This type alias is provided for backwards compatibility with existing code that references the prior non-generic stream type by name.
type ControllerService_SessionServer = grpc.BidiStreamingServer[SessionRequest, SessionResponse]

func _ControllerService_UploadCapture_Handler(srv interface{}, stream grpc.ServerStream) error {
	return srv.(ControllerServiceServer).UploadCapture(&grpc.GenericServerStream[UploadCaptureRequest, UploadCaptureResponse]{ServerStream: stream})
}

// This type alias is provided for backwards compatibility with existing code that references the prior non-generic stream type by name.
type ControllerService_UploadCaptureServer = grpc.ClientStreamingServer[UploadCaptureRequest, UploadCaptureResponse]

// ControllerService_ServiceDesc is the grpc.ServiceDesc for ControllerService service.
// It's only intended for direct use with grpc.RegisterService,
// and not to be introspected or modified (even as a copy)
var ControllerService_ServiceDesc = grpc.ServiceDesc{
	ServiceName: "fps.agent.v1.ControllerService",
	HandlerType: (*ControllerServiceServer)(nil),
	Methods: []grpc.MethodDesc{
		{
			MethodName: "Register",
			Handler:    _ControllerService_Register_Handler,
		},
	},
	Streams: []grpc.StreamDesc{
		{
			StreamName:    "Session",
			Handler:       _ControllerService_Session_Handler,
			ServerStreams: true,
			ClientStreams: true,
		},
		{
			StreamName:    "UploadCapture",
			Handler:       _ControllerService_UploadCapture_Handler,
			ClientStreams: true,
		},
	},
	Metadata: "fps/agent/v1/agent.proto",
}
