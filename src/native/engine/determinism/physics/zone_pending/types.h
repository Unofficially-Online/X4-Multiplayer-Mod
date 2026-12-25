/* Zone pending, part: the pass, both call sites and the wait limit. */

#define ZPEND_FN 0x83e960u
#define ZPEND_FN_SIZE 0x554u
#define ZPEND_FN_SHA "e7ce0741dc8ed391a44a006c4c67434c77d49d078b17a37f85e2a034a79ee2e2"
#define ZPEND_IMPORT X4_RVA_IMPORT_TRY_ENTER_CRITICAL_SECTION /* the import slot of TryEnterCriticalSection */
/* The stub's place on the slots' near page; test_near_page() checks that no two stubs share bytes. */
#define ZPEND_STUB 0x700u
#define ZPEND_FRAME_CALL 0x9fe427u /* UniverseFrameUpdate: call 0x83e960 */
#define ZPEND_FRAME_RETURN 0x9fe42cu
#define ZPEND_WAIT_MS 5000u
#define ZPEND_SITES 2u
