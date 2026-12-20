/* Load-time constructors that need their caller chain as well as the direct caller. */
#define RID_JUNCTION_RVA 0x5c0017u
#define RID_LOAD_STACK_RVA X4_RVA_COMPONENT_CONSTRUCTOR_ASSIGN_RETURN
#define RID_MAP_ROUTE_LO 0xde4310u
#define RID_MAP_ROUTE_HI 0xde49f9u
#define RID_COURSE_ROUTE_RET 0xa32fe3u
/* An object's action container: one runtime ID per action, made at the first ask (a client's own message
 * listener or UI asks it during a load too). */
#define RID_ACTION_ID_RVA 0x350ecbu
/* The allocator of the parts an object's attention change makes (under SetAttention's handler, among other
 * askers): a load walks its stack so that a view object's parts take that object's list there too. */
#define RID_ATTENTION_PART_RVA 0x116922du

/* Match both the component constructor and the display's UI element factory. */
static const uint32_t rid_load_display_path[] = {RID_LOAD_STACK_RVA, 0x7429dcu, 0x80d42eu,
                                                 0x8e26cau,          0x86936cu, 0xaf0fc0u};
